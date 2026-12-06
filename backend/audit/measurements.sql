SET SESSION time_zone = '+00:00';
SET SESSION TRANSACTION READ ONLY;
START TRANSACTION WITH CONSISTENT SNAPSHOT;

SELECT JSON_OBJECT('section','overview','measurements',COUNT(*),'meters',COUNT(DISTINCT merilno_mesto_id),'readingTypes',COUNT(DISTINCT reading_type),'offGrid',SUM(MOD(TIME_TO_SEC(TIME(cas_utc)),900)<>0),'timezoneAvailable',CONVERT_TZ('2026-03-29 01:00:00','+00:00','Europe/Ljubljana') IS NOT NULL) FROM meritve;

SELECT JSON_OBJECT('section','series','meterId',merilno_mesto_id,'readingType',reading_type,'count',COUNT(*),'firstUtc',MIN(cas_utc),'lastUtc',MAX(cas_utc),'minimum',CAST(MIN(vrednost) AS CHAR),'maximum',CAST(MAX(vrednost) AS CHAR),'rawValueSum',CAST(SUM(vrednost) AS CHAR),'zeroCount',SUM(vrednost=0),'negativeCount',SUM(vrednost<0),'annotatedCount',SUM(COALESCE(JSON_LENGTH(reading_qualities),0)>0)) FROM meritve GROUP BY merilno_mesto_id,reading_type ORDER BY merilno_mesto_id,reading_type;

WITH ordered AS (SELECT merilno_mesto_id,reading_type,cas_utc,LAG(cas_utc) OVER(PARTITION BY merilno_mesto_id,reading_type ORDER BY cas_utc) AS previous FROM meritve)
SELECT JSON_OBJECT('section','cadence','meterId',merilno_mesto_id,'readingType',reading_type,'non900SecondSteps',SUM(previous IS NOT NULL AND TIMESTAMPDIFF(SECOND,previous,cas_utc)<>900),'maximumStepSeconds',MAX(TIMESTAMPDIFF(SECOND,previous,cas_utc))) FROM ordered GROUP BY merilno_mesto_id,reading_type;

SELECT JSON_OBJECT('section','duplicates','groups',COUNT(*)) FROM (SELECT merilno_mesto_id,reading_type,cas_utc FROM meritve GROUP BY merilno_mesto_id,reading_type,cas_utc HAVING COUNT(*)>1) d;

SELECT JSON_OBJECT('section','sourceTime','unparseable',SUM(CONVERT_TZ(STR_TO_DATE(LEFT(cas_izvorni,19),'%Y-%m-%dT%H:%i:%s'),RIGHT(cas_izvorni,6),'+00:00') IS NULL),'utcMismatch',SUM(CONVERT_TZ(STR_TO_DATE(LEFT(cas_izvorni,19),'%Y-%m-%dT%H:%i:%s'),RIGHT(cas_izvorni,6),'+00:00')<>cas_utc),'ljubljanaMismatch',SUM(CONVERT_TZ(cas_utc,'+00:00','Europe/Ljubljana')<>STR_TO_DATE(LEFT(cas_izvorni,19),'%Y-%m-%dT%H:%i:%s'))) FROM meritve;

SELECT JSON_OBJECT('section','qualityCode','code',q.code,'count',COUNT(*)) FROM meritve m JOIN JSON_TABLE(m.reading_qualities,'$[*]' COLUMNS(code VARCHAR(100) PATH '$.readingQualityType')) q GROUP BY q.code ORDER BY q.code;

SELECT JSON_OBJECT('section','powerCheck','meterId',e.merilno_mesto_id,'energyCount',COUNT(*),'pairedCount',COUNT(p.id),'missingPowerCount',SUM(p.id IS NULL),'missingPowerFirstUtc',MIN(CASE WHEN p.id IS NULL THEN e.cas_utc END),'missingPowerLastUtc',MAX(CASE WHEN p.id IS NULL THEN e.cas_utc END),'mismatchCount',SUM(p.id IS NOT NULL AND p.vrednost<>4*e.vrednost),'maximumAbsoluteDifference',CAST(MAX(ABS(p.vrednost-4*e.vrednost)) AS CHAR)) FROM meritve e LEFT JOIN meritve p ON p.merilno_mesto_id=e.merilno_mesto_id AND p.cas_utc=e.cas_utc AND p.reading_type='32.0.2.4.1.2.37.0.0.0.0.0.0.0.0.3.38.0' WHERE e.reading_type='32.0.2.4.1.2.12.0.0.0.0.0.0.0.0.3.72.0' GROUP BY e.merilno_mesto_id;

SELECT JSON_OBJECT('section','pairedEnergy','meterId',i.merilno_mesto_id,'count',COUNT(*),'missingExportCount',SUM(x.id IS NULL),'bothPositiveCount',SUM(i.vrednost>0 AND x.vrednost>0)) FROM meritve i LEFT JOIN meritve x ON x.merilno_mesto_id=i.merilno_mesto_id AND x.cas_utc=i.cas_utc AND x.reading_type='32.0.2.4.19.2.12.0.0.0.0.0.0.0.0.3.72.0' WHERE i.reading_type='32.0.2.4.1.2.12.0.0.0.0.0.0.0.0.3.72.0' GROUP BY i.merilno_mesto_id;

WITH daily AS (SELECT merilno_mesto_id,reading_type,DATE(CONVERT_TZ(cas_utc-INTERVAL 15 MINUTE,'+00:00','Europe/Ljubljana')) AS day,COUNT(*) AS actual FROM meritve GROUP BY merilno_mesto_id,reading_type,day), counted AS (SELECT *,TIMESTAMPDIFF(SECOND,CONVERT_TZ(CONCAT(day,' 00:00:00'),'Europe/Ljubljana','+00:00'),CONVERT_TZ(CONCAT(day+INTERVAL 1 DAY,' 00:00:00'),'Europe/Ljubljana','+00:00'))/900 AS expected FROM daily)
SELECT JSON_OBJECT('section','dailyCoverage','timestampMeaning','intervalEnd','meterId',merilno_mesto_id,'readingType',reading_type,'firstDay',MIN(day),'lastDay',MAX(day),'presentDays',COUNT(*),'completePresentDays',SUM(actual=expected),'incompletePresentDays',SUM(actual<>expected),'missingWithinPresentDays',SUM(GREATEST(expected-actual,0)),'days92',SUM(expected=92),'days100',SUM(expected=100)) FROM counted GROUP BY merilno_mesto_id,reading_type;

SELECT JSON_OBJECT('section','dayExample','date','2026-11-27','meterId',merilno_mesto_id,'readingType',reading_type,'count',COUNT(*),'firstEndUtc',MIN(cas_utc),'lastEndUtc',MAX(cas_utc),'rawValueSum',CAST(SUM(vrednost) AS CHAR),'maximum',CAST(MAX(vrednost) AS CHAR),'annotatedCount',SUM(COALESCE(JSON_LENGTH(reading_qualities),0)>0)) FROM meritve WHERE cas_utc>'2026-11-26 23:00:00' AND cas_utc<='2026-11-27 23:00:00' GROUP BY merilno_mesto_id,reading_type;

SELECT JSON_OBJECT('section','intervalExample','meterId',e.merilno_mesto_id,'endUtc',e.cas_utc,'originalEnd',e.cas_izvorni,'energyImport',CAST(e.vrednost AS CHAR),'energyExport',CAST(x.vrednost AS CHAR),'averageImportPower',CAST(p.vrednost AS CHAR)) FROM meritve e JOIN meritve x ON x.merilno_mesto_id=e.merilno_mesto_id AND x.cas_utc=e.cas_utc AND x.reading_type='32.0.2.4.19.2.12.0.0.0.0.0.0.0.0.3.72.0' JOIN meritve p ON p.merilno_mesto_id=e.merilno_mesto_id AND p.cas_utc=e.cas_utc AND p.reading_type='32.0.2.4.1.2.37.0.0.0.0.0.0.0.0.3.38.0' WHERE e.merilno_mesto_id=1 AND e.reading_type='32.0.2.4.1.2.12.0.0.0.0.0.0.0.0.3.72.0' AND e.cas_utc IN ('2026-11-26 23:15:00','2026-11-27 11:15:00','2026-11-27 23:00:00') ORDER BY e.cas_utc;

COMMIT;

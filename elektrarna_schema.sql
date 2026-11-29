-- MySQL dump 10.13  Distrib 8.0.46, for Linux (x86_64)
--
-- Host: localhost    Database: moj_elektro_elektrarna_si
-- ------------------------------------------------------
-- Server version	8.0.46-0ubuntu0.24.04.5

/*!40101 SET @OLD_CHARACTER_SET_CLIENT=@@CHARACTER_SET_CLIENT */;
/*!40101 SET @OLD_CHARACTER_SET_RESULTS=@@CHARACTER_SET_RESULTS */;
/*!40101 SET @OLD_COLLATION_CONNECTION=@@COLLATION_CONNECTION */;
/*!50503 SET NAMES utf8mb4 */;
/*!40103 SET @OLD_TIME_ZONE=@@TIME_ZONE */;
/*!40103 SET TIME_ZONE='+00:00' */;
/*!40014 SET @OLD_UNIQUE_CHECKS=@@UNIQUE_CHECKS, UNIQUE_CHECKS=0 */;
/*!40014 SET @OLD_FOREIGN_KEY_CHECKS=@@FOREIGN_KEY_CHECKS, FOREIGN_KEY_CHECKS=0 */;
/*!40101 SET @OLD_SQL_MODE=@@SQL_MODE, SQL_MODE='NO_AUTO_VALUE_ON_ZERO' */;
/*!40111 SET @OLD_SQL_NOTES=@@SQL_NOTES, SQL_NOTES=0 */;

--
-- Table structure for table `merilna_mesta`
--

DROP TABLE IF EXISTS `merilna_mesta`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!50503 SET character_set_client = utf8mb4 */;
CREATE TABLE `merilna_mesta` (
  `id` int unsigned NOT NULL AUTO_INCREMENT,
  `usage_point` varchar(50) NOT NULL,
  `narocnik` varchar(100) DEFAULT NULL,
  `naziv` varchar(150) DEFAULT NULL,
  `ustvarjeno` timestamp NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY (`id`),
  UNIQUE KEY `usage_point` (`usage_point`)
) ENGINE=InnoDB AUTO_INCREMENT=22 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;

--
-- Table structure for table `meritve`
--

DROP TABLE IF EXISTS `meritve`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!50503 SET character_set_client = utf8mb4 */;
CREATE TABLE `meritve` (
  `id` bigint unsigned NOT NULL AUTO_INCREMENT,
  `merilno_mesto_id` int unsigned NOT NULL,
  `reading_type` varchar(100) NOT NULL,
  `cas_utc` datetime NOT NULL,
  `cas_izvorni` varchar(40) NOT NULL,
  `vrednost` varchar(50) NOT NULL,
  `reading_qualities` json DEFAULT NULL,
  `uvozeno` timestamp NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY (`id`),
  UNIQUE KEY `unikatna_meritev` (`merilno_mesto_id`,`reading_type`,`cas_utc`)
) ENGINE=InnoDB AUTO_INCREMENT=5261761 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;

--
-- Table structure for table `uvozi`
--

DROP TABLE IF EXISTS `uvozi`;
/*!40101 SET @saved_cs_client     = @@character_set_client */;
/*!50503 SET character_set_client = utf8mb4 */;
CREATE TABLE `uvozi` (
  `id` bigint unsigned NOT NULL AUTO_INCREMENT,
  `merilno_mesto_id` int unsigned NOT NULL,
  `datum_od` date NOT NULL,
  `datum_do` date NOT NULL,
  `zacetek` datetime DEFAULT CURRENT_TIMESTAMP,
  `konec` datetime DEFAULT NULL,
  `status` varchar(20) NOT NULL DEFAULT 'v_teku',
  `stevilo_meritev` int unsigned DEFAULT '0',
  `napaka` text,
  PRIMARY KEY (`id`),
  KEY `idx_mesto_obdobje` (`merilno_mesto_id`,`datum_od`,`datum_do`)
) ENGINE=InnoDB AUTO_INCREMENT=1450 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;
/*!40101 SET character_set_client = @saved_cs_client */;
/*!40103 SET TIME_ZONE=@OLD_TIME_ZONE */;

/*!40101 SET SQL_MODE=@OLD_SQL_MODE */;
/*!40014 SET FOREIGN_KEY_CHECKS=@OLD_FOREIGN_KEY_CHECKS */;
/*!40014 SET UNIQUE_CHECKS=@OLD_UNIQUE_CHECKS */;
/*!40101 SET CHARACTER_SET_CLIENT=@OLD_CHARACTER_SET_CLIENT */;
/*!40101 SET CHARACTER_SET_RESULTS=@OLD_CHARACTER_SET_RESULTS */;
/*!40101 SET COLLATION_CONNECTION=@OLD_COLLATION_CONNECTION */;
/*!40111 SET SQL_NOTES=@OLD_SQL_NOTES */;

-- Dump completed on 2026-11-28 12:11:54

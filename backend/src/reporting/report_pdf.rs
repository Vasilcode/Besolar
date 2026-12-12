use lopdf::{Document, Object, Stream, dictionary};

const A4_WIDTH: f32 = 595.28;
const FOOTER_MARGIN: f32 = 40.0;

pub fn number_content_pages(pdf: &[u8]) -> lopdf::Result<Vec<u8>> {
    let mut document = Document::load_mem(pdf)?;
    let pages = document.get_pages();
    let count = pages
        .len()
        .checked_sub(1)
        .filter(|&count| count > 0)
        .ok_or(lopdf::Error::PageNumberNotFound(2))?;
    let font = document.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    document.catalog_mut()?.set(
        "PageLabels",
        dictionary! {
            "Nums" => vec![
                0.into(),
                dictionary! { "P" => Object::string_literal("Naslovnica") }.into(),
                1.into(),
                dictionary! { "S" => "D", "St" => 1 }.into(),
            ],
        },
    );

    let right = A4_WIDTH - FOOTER_MARGIN;
    for (number, page) in pages.into_values().skip(1).enumerate() {
        let number = number + 1;
        let label = format!("Stran {number} / {count}");
        let name = format!("ElektrarnaFooter{number}");
        let line = format!("0.65 0.71 0.62 RG 0.5 w {FOOTER_MARGIN} 33 m {right} 33 l S");
        let text = format!(
            "BT /FooterFont 8 Tf 0.21 0.29 0.23 rg {FOOTER_MARGIN} 19 Td (elektrarna.si) Tj {} 0 Td ({label}) Tj ET",
            right - FOOTER_MARGIN - 58.0
        );
        let footer = document.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Form",
                "BBox" => vec![0.into(), 0.into(), A4_WIDTH.into(), FOOTER_MARGIN.into()],
                "Resources" => dictionary! { "Font" => dictionary! { "FooterFont" => font } },
            },
            format!("{line}\n{text}\n").into_bytes(),
        ));
        document.add_xobject(page, name.as_bytes(), footer)?;
        document.add_page_contents(page, format!("\nq /{name} Do Q\n").into_bytes())?;
    }

    let mut output = Vec::new();
    document.save_to(&mut output)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_is_unnumbered_and_content_starts_at_one_with_shared_page_resources() {
        let mut document = Document::new();
        let pages_id = document.new_object_id();
        let kids: Vec<Object> = (0..3)
            .map(|_| {
                let content = document.add_object(Stream::new(dictionary! {}, b"q Q".to_vec()));
                document
                    .add_object(dictionary! {
                        "Type" => "Page", "Parent" => pages_id, "Contents" => content,
                    })
                    .into()
            })
            .collect();
        let resources = document.add_object(dictionary! {});
        document.objects.insert(
            pages_id,
            dictionary! {
                "Type" => "Pages",
                "Kids" => kids,
                "Count" => 3,
                "MediaBox" => vec![0.into(), 0.into(), A4_WIDTH.into(), 841.89.into()],
                "Resources" => resources,
            }
            .into(),
        );
        let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        document.trailer.set("Root", catalog);
        let mut pdf = Vec::new();
        document.save_to(&mut pdf).unwrap();

        let result = Document::load_mem(&number_content_pages(&pdf).unwrap()).unwrap();
        let pages = result.get_pages();
        assert_eq!(pages.len(), 3);
        let cover = String::from_utf8(result.get_page_content(pages[&1])).unwrap();
        assert_eq!(cover.trim(), "q Q");
        for number in [1, 2] {
            let page = pages[&(number + 1)];
            let name = format!("ElektrarnaFooter{number}");
            let content = String::from_utf8(result.get_page_content(page)).unwrap();
            assert!(content.contains(&format!("/{name} Do")));
        }
        let mut footers: Vec<_> = result
            .objects
            .values()
            .filter_map(|object| object.as_stream().ok())
            .filter_map(|stream| std::str::from_utf8(&stream.content).ok())
            .filter(|content| content.contains("/FooterFont 8 Tf"))
            .collect();
        footers.sort_unstable();
        assert_eq!(footers.len(), 2);
        assert!(footers[0].contains("(Stran 1 / 2)"));
        assert!(footers[1].contains("(Stran 2 / 2)"));
    }
}

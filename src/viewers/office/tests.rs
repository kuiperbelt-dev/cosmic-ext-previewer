// SPDX-License-Identifier: GPL-3.0-only

use super::package::testing::{write, zip_of};
use super::*;
use std::time::Instant;

const CT: &str = r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/></Types>"#;
const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
const WORKBOOK: &str = r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Costs" sheetId="1" r:id="rId1"/><sheet name="Notes" sheetId="2" r:id="rId2"/></sheets></workbook>"#;
const WORKBOOK_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings" Target="sharedStrings.xml"/></Relationships>"#;

fn sheet_xml(rows: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{rows}</sheetData></worksheet>"#
    )
}

fn shared(strings: &[&str]) -> String {
    let items: String = strings
        .iter()
        .map(|s| format!("<si><t>{s}</t></si>"))
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="{n}" uniqueCount="{n}">{items}</sst>"#,
        n = strings.len()
    )
}

fn xlsx(sheet1: &str, sheet2: &str, strings: &str) -> Vec<u8> {
    zip_of(&[
        ("[Content_Types].xml", CT.as_bytes()),
        ("_rels/.rels", ROOT_RELS.as_bytes()),
        ("xl/workbook.xml", WORKBOOK.as_bytes()),
        ("xl/_rels/workbook.xml.rels", WORKBOOK_RELS.as_bytes()),
        ("xl/worksheets/sheet1.xml", sheet1.as_bytes()),
        ("xl/worksheets/sheet2.xml", sheet2.as_bytes()),
        ("xl/sharedStrings.xml", strings.as_bytes()),
    ])
}

pub(crate) fn sample_xlsx() -> Vec<u8> {
    let s1 = sheet_xml(concat!(
        r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c><c r="C1" t="s"><v>2</v></c></row>"#,
        r#"<row r="2"><c r="A2" t="s"><v>3</v></c><c r="B2"><v>42</v></c><c r="C2"><f>B2*2</f><v>84</v></c></row>"#,
        r#"<row r="3"><c r="A3" t="inlineStr"><is><t>inline</t></is></c><c r="B3"><v>0.1</v></c><c r="C3" t="b"><v>1</v></c></row>"#,
    ));
    let s2 = sheet_xml(r#"<row r="2"><c r="B2" t="s"><v>4</v></c></row>"#);
    xlsx(
        &s1,
        &s2,
        &shared(&["Item", "Count", "Double", "bolts", "second sheet"]),
    )
}

fn cancel() -> CancelToken {
    CancelToken::default()
}

fn sheets(p: &Path, kind: Kind) -> sheet::Workbook {
    match load(p, kind, &cancel()) {
        Ok(Preview::Sheets(b)) => b,
        other => panic!("not sheets: {other:?}"),
    }
}

const XLSX: Kind = Kind::Spreadsheet(sheet::Format::Xlsx);
const ODS: Kind = Kind::Spreadsheet(sheet::Format::Ods);

#[test]
fn xlsx_shows_every_sheet_with_cached_formula_values() {
    let (_d, p) = write("t.xlsx", &sample_xlsx());
    let book = sheets(&p, XLSX);
    assert_eq!(book.sheets.len(), 2);
    let s = &book.sheets[0];
    assert_eq!(s.name, "Costs");
    assert_eq!(
        s.rows,
        vec![
            vec!["Item", "Count", "Double"],
            vec!["bolts", "42", "84"],
            vec!["inline", "0.1", "TRUE"],
        ]
    );
    assert!(sheet::has_header(&s.rows));
    assert_eq!((s.more_rows, s.more_cols), (0, 0));
    // A sheet whose data starts at B2 keeps its A1 origin.
    assert_eq!(
        book.sheets[1].rows,
        vec![vec!["", ""], vec!["", "second sheet"]]
    );
}

#[test]
fn xlsx_counts_what_lies_past_the_caps_without_building_it() {
    // A1 and the last cell of the sheet: a dense range would be 17 billion
    // cells.
    let s1 = sheet_xml(concat!(
        r#"<row r="1"><c r="A1"><v>1</v></c></row>"#,
        r#"<row r="1048576"><c r="XFD1048576"><v>2</v></c></row>"#,
    ));
    let (_d, p) = write("far.xlsx", &xlsx(&s1, &sheet_xml(""), &shared(&[])));
    let start = Instant::now();
    let book = sheets(&p, XLSX);
    assert!(start.elapsed().as_secs() < 5);
    let s = &book.sheets[0];
    assert_eq!(s.rows.len(), 1);
    assert_eq!(s.rows[0].len(), sheet::MAX_COLS);
    assert_eq!(s.more_rows, 1_048_576 - sheet::MAX_ROWS as u64);
    assert_eq!(s.more_cols, 16_384 - sheet::MAX_COLS as u64);
    assert!(s.counted);
}

#[test]
fn xlsx_whose_shared_strings_inflate_past_the_cap_is_refused() {
    let mut huge =
        String::from(r#"<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#);
    let item = format!("<si><t>{}</t></si>", "a".repeat(1000));
    while huge.len() as u64 <= package::MAX_ENTRY_BYTES {
        huge.push_str(&item);
    }
    huge.push_str("</sst>");
    let (_d, p) = write("bomb.xlsx", &xlsx(&sheet_xml(""), &sheet_xml(""), &huge));
    assert!(
        std::fs::metadata(&p).unwrap().len() < 2_000_000,
        "the bomb is small on disk"
    );
    let err = load(&p, XLSX, &cancel()).unwrap_err();
    assert!(err.contains("too large"), "{err}");
}

#[test]
fn malformed_spreadsheets_are_errors_not_panics() {
    let broken = xlsx("<worksheet><sheetData><row r=\"1\"><c r=\"A1\"", "", "");
    let (_d, p) = write("broken.xlsx", &broken);
    assert!(load(&p, XLSX, &cancel()).is_err());
    let (_d2, junk) = write("junk.xls", b"\xd0\xcf\x11\xe0 not a real compound file");
    assert!(load(&junk, Kind::Spreadsheet(sheet::Format::Xls), &cancel()).is_err());
    let (_d3, ods) = write(
        "broken.ods",
        &zip_of(&[("content.xml", b"<office:document-content><table:table")]),
    );
    assert!(load(&ods, ODS, &cancel()).is_err());
}

fn ods(body: &str) -> Vec<u8> {
    let content = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><office:body><office:spreadsheet>{body}</office:spreadsheet></office:body></office:document-content>"#
    );
    zip_of(&[
        (
            "mimetype",
            b"application/vnd.oasis.opendocument.spreadsheet",
        ),
        ("content.xml", content.as_bytes()),
    ])
}

#[test]
fn ods_reads_text_values_repeats_and_sheets() {
    let body = concat!(
        r#"<table:table table:name="Plan">"#,
        r#"<table:table-row><table:table-cell office:value-type="string"><text:p>Part</text:p></table:table-cell><table:table-cell office:value-type="string"><text:p>Qty</text:p></table:table-cell></table:table-row>"#,
        r#"<table:table-row table:number-rows-repeated="2"><table:table-cell office:value-type="string"><text:p>M3<text:s text:c="2"/>bolt &amp; nut</text:p></table:table-cell><table:table-cell office:value-type="float" office:value="4"/></table:table-row>"#,
        r#"<table:table-row><table:table-cell table:number-columns-repeated="3"/><table:table-cell office:value-type="float" office:value="1.5"><text:p>1.50</text:p></table:table-cell></table:table-row>"#,
        r#"<table:table-row table:number-rows-repeated="1048570"><table:table-cell table:number-columns-repeated="1024"/></table:table-row>"#,
        r#"</table:table><table:table table:name="Empty"/>"#,
    );
    let (_d, p) = write("t.ods", &ods(body));
    let book = sheets(&p, ODS);
    assert_eq!(book.sheets.len(), 2);
    let s = &book.sheets[0];
    assert_eq!(s.name, "Plan");
    assert_eq!(
        s.rows,
        vec![
            vec!["Part", "Qty", "", ""],
            vec!["M3  bolt & nut", "4", "", ""],
            vec!["M3  bolt & nut", "4", "", ""],
            vec!["", "", "", "1.50"],
        ]
    );
    assert_eq!(
        (s.more_rows, s.more_cols),
        (0, 0),
        "trailing empty rows are not data"
    );
    assert_eq!(book.sheets[1].name, "Empty");
    assert!(book.sheets[1].rows.is_empty());
}

#[test]
fn an_ods_repeat_bomb_stays_within_the_caps() {
    // Every cell of the sheet filled through repeats: calamine would expand
    // this to 100 million cells.
    let body = r#"<table:table table:name="Bomb"><table:table-row table:number-rows-repeated="1048576"><table:table-cell table:number-columns-repeated="16384" office:value-type="float" office:value="7"/></table:table-row></table:table>"#;
    let rest = r#"<table:table table:name="E"/>"#.repeat(sheet::MAX_SHEETS + 2);
    let (_d, p) = write("bomb.ods", &ods(&format!("{body}{rest}")));
    let start = Instant::now();
    let book = sheets(&p, ODS);
    assert!(start.elapsed().as_secs() < 2, "{:?}", start.elapsed());
    assert_eq!(book.more_sheets, 3);
    let s = &book.sheets[0];
    assert_eq!(s.rows.len(), sheet::MAX_ROWS);
    assert!(
        s.rows
            .iter()
            .all(|r| r.len() == sheet::MAX_COLS && r.iter().all(|c| c == "7"))
    );
    assert_eq!(s.more_rows, 1_048_576 - sheet::MAX_ROWS as u64);
    assert_eq!(s.more_cols, 16_384 - sheet::MAX_COLS as u64);
}

const W_NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;

fn docx(body: &str, styles: Option<&str>) -> Vec<u8> {
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><w:document {W_NS}><w:body>{body}</w:body></w:document>"#
    );
    let mut entries: Vec<(&str, &[u8])> = vec![("word/document.xml", doc.as_bytes())];
    let styles = styles.map(|s| format!(r#"<?xml version="1.0"?><w:styles {W_NS}>{s}</w:styles>"#));
    if let Some(s) = &styles {
        entries.push(("word/styles.xml", s.as_bytes()));
    }
    zip_of(&entries)
}

fn para(style: Option<&str>, text: &str) -> String {
    let ppr = style.map_or(String::new(), |s| {
        format!(r#"<w:pPr><w:pStyle w:val="{s}"/></w:pPr>"#)
    });
    format!("<w:p>{ppr}<w:r><w:t>{text}</w:t></w:r></w:p>")
}

#[test]
fn docx_keeps_headings_lists_tables_and_content_controls() {
    use document::Block;
    let body = [
        para(Some("Title"), "Report"),
        // A localized style id resolved through styles.xml.
        para(Some("berschrift1"), "Intro"),
        r#"<w:p><w:r><w:t xml:space="preserve">Hello </w:t></w:r><w:r><w:tab/><w:t>world</w:t></w:r></w:p>"#.to_string(),
        r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="3"/></w:numPr></w:pPr><w:r><w:t>nested item</w:t></w:r></w:p>"#.to_string(),
        r#"<w:tbl><w:tr><w:tc><w:p><w:r><w:t>Name</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Qty</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>1</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#.to_string(),
        format!("<w:sdt><w:sdtContent>{}</w:sdtContent></w:sdt>", para(None, "inside a control")),
        para(None, ""),
    ]
    .concat();
    let styles = r#"<w:style w:type="paragraph" w:styleId="berschrift1"><w:name w:val="heading 1"/></w:style>"#;
    let (_d, p) = write("t.docx", &docx(&body, Some(styles)));
    let Ok(Preview::Document(doc)) = load(&p, Kind::Docx, &cancel()) else {
        panic!("not a document");
    };
    assert_eq!(
        doc.blocks,
        vec![
            Block::Heading(0, "Report".into()),
            Block::Heading(1, "Intro".into()),
            Block::Paragraph("Hello  world".into()),
            Block::ListItem(1, "nested item".into()),
            Block::Table(vec![
                vec!["Name".into(), "Qty".into()],
                vec!["a".into(), "1".into()]
            ]),
            Block::Paragraph("inside a control".into()),
        ]
    );
    assert!(!doc.truncated);
}

#[test]
fn a_huge_docx_is_cut_at_the_block_cap() {
    let body = para(None, "line").repeat(document::MAX_BLOCKS + 10);
    let (_d, p) = write("long.docx", &docx(&body, None));
    let Ok(Preview::Document(doc)) = load(&p, Kind::Docx, &cancel()) else {
        panic!("not a document");
    };
    assert_eq!(doc.blocks.len(), document::MAX_BLOCKS);
    assert!(doc.truncated);
}

#[test]
fn hostile_docx_xml_is_refused() {
    let lol = r#"<?xml version="1.0"?><!DOCTYPE d [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;"><!ENTITY c "&b;&b;&b;&b;&b;&b;&b;&b;&b;&b;">]><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>&c;</w:t></w:r></w:p></w:body></w:document>"#;
    let (_d, p) = write(
        "lol.docx",
        &zip_of(&[("word/document.xml", lol.as_bytes())]),
    );
    assert!(load(&p, Kind::Docx, &cancel()).is_err());
    let (_d2, p2) = write(
        "bad.docx",
        &zip_of(&[("word/document.xml", b"<w:document><w:body><w:p>")]),
    );
    assert!(load(&p2, Kind::Docx, &cancel()).is_err());
    let (_d3, p3) = write("empty.docx", &zip_of(&[("other.xml", b"<a/>")]));
    assert!(load(&p3, Kind::Docx, &cancel()).is_err());
}

fn jpeg(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbImage::from_pixel(w, h, image::Rgb([200, 30, 10]));
    let mut out = Vec::new();
    img.write_to(
        &mut std::io::Cursor::new(&mut out),
        image::ImageFormat::Jpeg,
    )
    .unwrap();
    out
}

const P_NS: &str = r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;

fn slide(title: &str, body: &str) -> String {
    format!(
        r#"<p:sld {P_NS}><p:cSld><p:spTree><p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>{title}</a:t></a:r></a:p></p:txBody></p:sp><p:sp><p:txBody><a:p><a:r><a:t>{body}</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#
    )
}

#[test]
fn pptx_prefers_its_thumbnail_and_falls_back_to_slide_text_in_order() {
    use document::Block;
    let s1 = slide("First", "one");
    let s2 = slide("Second", "two");
    let s10 = slide("Tenth", "ten");
    let slides: Vec<(&str, &[u8])> = vec![
        ("ppt/slides/slide10.xml", s10.as_bytes()),
        ("ppt/slides/slide2.xml", s2.as_bytes()),
        ("ppt/slides/slide1.xml", s1.as_bytes()),
    ];
    let (_d, p) = write("t.pptx", &zip_of(&slides));
    let Ok(Preview::Document(doc)) = load(&p, Kind::Pptx, &cancel()) else {
        panic!("not slide text");
    };
    assert_eq!(
        doc.blocks,
        vec![
            Block::Heading(1, "Slide 1".into()),
            Block::Heading(2, "First".into()),
            Block::Paragraph("one".into()),
            Block::Heading(1, "Slide 2".into()),
            Block::Heading(2, "Second".into()),
            Block::Paragraph("two".into()),
            Block::Heading(1, "Slide 3".into()),
            Block::Heading(2, "Tenth".into()),
            Block::Paragraph("ten".into()),
        ]
    );
    let thumb = jpeg(64, 48);
    let mut with_thumb = slides.clone();
    with_thumb.push(("docProps/thumbnail.jpeg", &thumb));
    let (_d2, p2) = write("thumb.pptx", &zip_of(&with_thumb));
    assert!(matches!(
        load(&p2, Kind::Pptx, &cancel()),
        Ok(Preview::Picture(_))
    ));
}

#[test]
fn numbers_read_as_a_spreadsheet_shows_them() {
    assert_eq!(sheet::format_number(84.0), "84");
    assert_eq!(sheet::format_number(0.1 + 0.2), "0.3");
    assert_eq!(sheet::format_number(-2.5), "-2.5");
    assert_eq!(sheet::format_number(1234567.891), "1234567.891");
    assert_eq!(sheet::format_number(1e20), "100000000000000000000");
}

#[test]
fn an_ods_cell_repeated_across_columns_fills_each_column() {
    let body = r#"<table:table table:name="R"><table:table-row><table:table-cell table:number-columns-repeated="3" office:value-type="string"><text:p>x</text:p></table:table-cell><table:table-cell office:value-type="float" office:value="2"/></table:table-row></table:table>"#;
    let (_d, p) = write("rep.ods", &ods(body));
    assert_eq!(
        sheets(&p, ODS).sheets[0].rows,
        vec![vec!["x", "x", "x", "2"]]
    );
}

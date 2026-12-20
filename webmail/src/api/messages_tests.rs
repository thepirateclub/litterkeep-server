use super::*;
#[test]
fn attachment_headers_escape_names_and_reject_unknown_sections() {
    let item = Attachment {
        section: "2".to_owned(),
        filename: "we\"ird\\a.pdf".to_owned(),
        media_type: "application/pdf".to_owned(),
        size: Some(1024),
    };
    let (kind, disposition) =
        attachment_headers(std::slice::from_ref(&item), "2").expect("headers");
    assert_eq!(kind, "application/pdf");
    assert_eq!(disposition, "attachment; filename=\"we\\\"ird\\\\a.pdf\"");
    assert_eq!(
        content_disposition("a\r\nb.txt"),
        "attachment; filename=\"ab.txt\""
    );
    assert_eq!(
        attachment_headers(std::slice::from_ref(&item), "9"),
        Err(ApiError::NotFound)
    );
    assert_eq!(parse_uid("12"), Ok(12));
    assert!(matches!(parse_uid("0"), Err(ApiError::BadRequest(_))));
    assert_eq!(parse_section("1.2"), Ok("1.2".to_owned()));
    assert!(matches!(
        parse_section("1..2"),
        Err(ApiError::BadRequest(_))
    ));
}

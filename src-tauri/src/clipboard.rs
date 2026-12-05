use arboard::Clipboard;

pub fn read_text() -> Result<String, String> {
    let mut clipboard =
        Clipboard::new().map_err(|_| "Clipboard is unavailable in this session.".to_string())?;
    let text = clipboard
        .get_text()
        .map_err(|_| "Clipboard does not contain readable text.".to_string())?;
    if text.trim().is_empty() {
        return Err("Clipboard does not contain non-empty text.".into());
    }
    Ok(text)
}

pub fn available() -> bool {
    Clipboard::new().is_ok()
}

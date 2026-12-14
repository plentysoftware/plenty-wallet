//! Plain RFC 4180 CSV, read and written exactly as 0.20.4 did: commas, quotes doubled, line breaks inside quotes,
//! a blank line an empty row (Catima's files use them to split their parts), lines ending "\r\n".

/// The rows of a CSV file (a byte-order mark at the start is dropped).
pub fn parse(text: &str) -> Vec<Vec<String>> {
    let t = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut has_content = false;
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cell.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
            continue;
        }
        match c {
            '"' => {
                quoted = true;
                has_content = true;
            }
            ',' => {
                row.push(std::mem::take(&mut cell));
                has_content = true;
            }
            '\r' => {}
            '\n' => {
                if has_content || !cell.is_empty() {
                    row.push(std::mem::take(&mut cell));
                }
                rows.push(std::mem::take(&mut row));
                cell.clear();
                has_content = false;
            }
            _ => {
                cell.push(c);
                has_content = true;
            }
        }
    }
    if has_content || !cell.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

/// One cell, quoted when it holds a comma, a quote or a line break.
pub fn cell(v: &str) -> String {
    if v.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", v.replace('"', "\"\""))
    } else {
        v.to_string()
    }
}

/// One line of cells, ending "\r\n".
pub fn line(cells: &[&str]) -> String {
    let mut s = cells.iter().map(|c| cell(c)).collect::<Vec<_>>().join(",");
    s.push_str("\r\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ways() {
        assert_eq!(
            line(&["a", "b,c", "say \"hi\"", "x\ny"]),
            "a,\"b,c\",\"say \"\"hi\"\"\",\"x\ny\"\r\n"
        );
        let rows = parse("\u{feff}2\r\n\r\n_id\r\nShopping\r\na,\"b,c\",\"x\ny\"\r\n,\r\nlast");
        assert_eq!(rows.len(), 7);
        assert_eq!(rows[0], ["2"]);
        assert!(rows[1].is_empty());
        assert_eq!(rows[4], ["a", "b,c", "x\ny"]);
        assert_eq!(rows[5], ["", ""]);
        assert_eq!(rows[6], ["last"]);
        assert_eq!(parse("only"), [["only"]]);
        assert!(parse("").is_empty());
        assert_eq!(parse("\"unclosed"), [["unclosed"]]);
    }
}

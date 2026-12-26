//! Strict CSV. A permissive reader can silently turn half a password into another column.
//! KeePass 1.x requires every cell to be quoted and escapes with a backslash.
use super::*;

pub(super) struct Table {
    headers: Vec<String>,
    columns: HashMap<String, usize>,
    records: Vec<Vec<String>>,
}
pub(super) struct Row<'a> {
    columns: &'a HashMap<String, usize>,
    values: &'a [String],
}
impl Row<'_> {
    pub(super) fn get(&self, key: &str) -> &str {
        self.columns
            .get(key)
            .map(|&i| self.values[i].as_str())
            .unwrap_or_default()
    }
    pub(super) fn only_folder(&self) -> bool {
        self.columns
            .iter()
            .all(|(name, &index)| name == "folder" || self.values[index].is_empty())
    }
    pub(super) fn extra(&self, fields: &mut Vec<CustomField>, id: &str, keys: &[&str]) {
        for key in keys {
            let value = self.get(key);
            if !value.is_empty() {
                field(fields, id, key, value, CustomFieldKind::Password);
            }
        }
    }
}

impl Table {
    pub(super) fn read(input: &str, keepass: bool) -> Parsed<Self> {
        let mut rows = Records {
            chars: input.chars().peekable(),
            line: 1,
            start: 1,
            keepass,
        };
        let mut headers = rows.next()?.ok_or(Error::CsvEmptyFile)?;
        let mut columns = HashMap::new();
        for (i, key) in headers.iter_mut().enumerate() {
            *key = key.trim().to_owned();
            if columns.insert(key.to_ascii_lowercase(), i).is_some() {
                // Without a header these cells may contain actual passwords.
                return Err(Error::CsvDuplicateHeader.into());
            }
        }
        let mut records = vec![];

        while let Some(row) = rows.next()? {
            if row.len() != headers.len() {
                return Err(Failure(
                    Error::CsvRowColumnMismatch,
                    params([
                        ("rowNumber", &rows.start.to_string()),
                        ("actualColumns", &row.len().to_string()),
                        ("expectedColumns", &headers.len().to_string()),
                    ]),
                ));
            }
            if records.len() >= 100_000 || records.len() * headers.len() > 1_000_000 {
                return Err(Error::ImportLimit.into());
            }
            records.push(row);
        }
        Ok(Self {
            headers,
            columns,
            records,
        })
    }
    pub(super) fn has(&self, key: &str) -> bool {
        self.columns.contains_key(key)
    }
    pub(super) fn matches(&self, layout: &str) -> bool {
        self.headers
            .iter()
            .map(|s| s.to_ascii_lowercase())
            .eq(layout.split(',').map(str::to_ascii_lowercase))
    }
    pub(super) fn layouts(&self, layouts: &[&str]) -> Parsed<()> {
        if layouts.iter().any(|layout| self.matches(layout)) {
            return Ok(());
        }
        Err(Failure(
            Error::CsvUnknownHeaderVariant,
            params([
                ("actualColumns", &self.headers.len().to_string()),
                ("expected", &layouts.join(" | ")),
            ]),
        ))
    }
    pub(super) fn require(&self, columns: &str) -> Parsed<()> {
        let missing: Vec<_> = columns
            .split(',')
            .filter(|key| !self.has(&key.to_ascii_lowercase()))
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        Err(Failure(
            Error::CsvMissingHeader,
            params([("headers", &missing.join(", "))]),
        ))
    }
    pub(super) fn rows(&self) -> impl Iterator<Item = (usize, Row<'_>)> {
        self.records
            .iter()
            .map(|values| Row {
                columns: &self.columns,
                values,
            })
            .enumerate()
    }
}

struct Records<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    line: usize,
    start: usize,
    keepass: bool,
}
impl Records<'_> {
    fn next(&mut self) -> Parsed<Option<Vec<String>>> {
        use Error::CsvMalformedQuoting as Quoting;
        while self.chars.peek().is_some() {
            self.start = self.line;
            let quoted = self.chars.peek() == Some(&'"');
            let mut cells = Vec::new();
            loop {
                let mut value = String::new();
                if self.chars.next_if_eq(&'"').is_some() {
                    loop {
                        match self.chars.next().ok_or(Quoting)? {
                            '"' if !self.keepass && self.chars.next_if_eq(&'"').is_some() => {
                                value.push('"')
                            }
                            '"' => break,
                            '\\' if self.keepass => value.push(
                                self.chars
                                    .next_if(|c| matches!(c, '"' | '\\'))
                                    .ok_or(Quoting)?,
                            ),
                            c => {
                                if c == '\n' || (c == '\r' && self.chars.peek() != Some(&'\n')) {
                                    self.line += 1;
                                }
                                value.push(c);
                            }
                        }
                    }
                } else {
                    while let Some(c) = self.chars.next_if(|c| !matches!(c, ',' | '\n' | '\r')) {
                        if c == '"' {
                            return Err(Quoting.into());
                        }
                        value.push(c);
                    }
                    if self.keepass
                        && (!value.is_empty()
                            || !cells.is_empty()
                            || self.chars.peek() == Some(&','))
                    {
                        return Err(Quoting.into());
                    }
                }
                if cells.len() >= 512 {
                    return Err(Error::ImportLimit.into());
                }
                cells.push(value);
                match self.chars.next() {
                    Some(',') => continue,
                    Some('\r') => {
                        self.chars.next_if_eq(&'\n');
                        self.line += 1;
                    }
                    Some('\n') => self.line += 1,
                    None => {}
                    _ => return Err(Quoting.into()),
                }
                break;
            }
            if quoted || cells.len() > 1 || !cells[0].trim().is_empty() {
                return Ok(Some(cells));
            }
        }
        Ok(None)
    }
}

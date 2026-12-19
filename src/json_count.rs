//! A dependency-free JSON scanner: enough to count the direct members of one
//! object in a document. Used to read the Java Edition MaLiLib config layout
//! without pulling in a JSON crate.

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Parser<'a> {
    fn ws(&mut self) {
        while matches!(self.b.get(self.i), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.i += 1;
        }
    }

    fn string(&mut self) -> Option<&'a [u8]> {
        if self.b.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let start = self.i;
        while let Some(&c) = self.b.get(self.i) {
            match c {
                b'\\' => self.i += 2,
                b'"' => {
                    let end = self.i;
                    self.i += 1;
                    return Some(&self.b[start..end]);
                }
                _ => self.i += 1,
            }
        }
        None
    }

    fn skip_value(&mut self) -> Option<()> {
        self.ws();
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                self.ws();
                if self.b.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Some(());
                }
                loop {
                    self.ws();
                    self.string()?;
                    self.ws();
                    if self.b.get(self.i) != Some(&b':') {
                        return None;
                    }
                    self.i += 1;
                    self.skip_value()?;
                    self.ws();
                    match self.b.get(self.i)? {
                        b',' => self.i += 1,
                        b'}' => {
                            self.i += 1;
                            return Some(());
                        }
                        _ => return None,
                    }
                }
            }
            b'[' => {
                self.i += 1;
                self.ws();
                if self.b.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Some(());
                }
                loop {
                    self.skip_value()?;
                    self.ws();
                    match self.b.get(self.i)? {
                        b',' => self.i += 1,
                        b']' => {
                            self.i += 1;
                            return Some(());
                        }
                        _ => return None,
                    }
                }
            }
            b'"' => {
                self.string()?;
                Some(())
            }
            _ => {
                let start = self.i;
                while let Some(&c) = self.b.get(self.i) {
                    if matches!(c, b',' | b'}' | b']' | b' ' | b'\n' | b'\r' | b'\t') {
                        break;
                    }
                    self.i += 1;
                }
                (self.i > start).then_some(())
            }
        }
    }

    fn count_object_keys(&mut self) -> Option<usize> {
        self.ws();
        if self.b.get(self.i) != Some(&b'{') {
            return None;
        }
        self.i += 1;
        let mut n = 0usize;
        self.ws();
        if self.b.get(self.i) == Some(&b'}') {
            self.i += 1;
            return Some(0);
        }
        loop {
            self.ws();
            self.string()?;
            self.ws();
            if self.b.get(self.i) != Some(&b':') {
                return None;
            }
            self.i += 1;
            self.skip_value()?;
            n += 1;
            self.ws();
            match self.b.get(self.i)? {
                b',' => self.i += 1,
                b'}' => {
                    self.i += 1;
                    return Some(n);
                }
                _ => return None,
            }
        }
    }
}

/// Count the direct members of the top-level object's member `name`, when that
/// member is itself an object. `None` when the document is not a JSON object or
/// has no such object.
pub fn count_keys_in_object(src: &str, name: &str) -> Option<usize> {
    let src = src.trim_start_matches('\u{feff}');
    let mut p = Parser { b: src.as_bytes(), i: 0 };
    p.ws();
    if p.b.get(p.i) != Some(&b'{') {
        return None;
    }
    p.i += 1;
    p.ws();
    if p.b.get(p.i) == Some(&b'}') {
        return None;
    }
    loop {
        p.ws();
        let key = p.string()?;
        p.ws();
        if p.b.get(p.i) != Some(&b':') {
            return None;
        }
        p.i += 1;
        if key == name.as_bytes() {
            return p.count_object_keys();
        }
        p.skip_value()?;
        p.ws();
        match p.b.get(p.i) {
            Some(&b',') => p.i += 1,
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::count_keys_in_object;

    const FIXTURE: &str = include_str!("../tests/fixtures/malilib.json");

    #[test]
    fn counts_the_generic_options_of_the_java_fixture() {
        assert_eq!(count_keys_in_object(FIXTURE, "Generic"), Some(15));
    }

    #[test]
    fn counts_nested_objects_and_strings_with_braces() {
        let doc = r#"{"a":{"x":1,"y":{"z":"} {"},"w":[1,2,{"k":"v"}]},"b":2}"#;
        assert_eq!(count_keys_in_object(doc, "a"), Some(3));
    }

    #[test]
    fn rejects_something_that_is_not_a_json_object() {
        assert_eq!(count_keys_in_object("[1,2,3]", "Generic"), None);
        assert_eq!(count_keys_in_object("not json", "Generic"), None);
    }

    #[test]
    fn missing_member_is_none() {
        assert_eq!(count_keys_in_object("{\"Other\": {}}", "Generic"), None);
    }
}

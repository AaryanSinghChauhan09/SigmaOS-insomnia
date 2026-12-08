//! SigmaOS-insomnia — Insomnia API-client collection compatibility.
//!
//! Parses Insomnia export files (JSON with a `resources` array of
//! _type=workspace/request/environment/etc.) into a typed model.
//! Dependency-free minimal JSON reader targeted at Insomnia's
//! export schema.

use std::collections::BTreeMap;

// --- minimal JSON value ---
#[derive(Debug, Clone, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(BTreeMap<String, J>),
}

impl J {
    pub fn get(&self, k: &str) -> Option<&J> {
        if let J::Obj(m) = self {
            m.get(k)
        } else {
            None
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        if let J::Str(s) = self {
            Some(s)
        } else {
            None
        }
    }
    pub fn as_arr(&self) -> Option<&[J]> {
        if let J::Arr(a) = self {
            Some(a)
        } else {
            None
        }
    }
}

struct P<'a> {
    b: &'a [u8],
    i: usize,
}
impl<'a> P<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn peek(&self) -> u8 {
        *self.b.get(self.i).unwrap_or(&0)
    }
    fn val(&mut self) -> Option<J> {
        self.ws();
        match self.peek() {
            b'{' => self.obj(),
            b'[' => self.arr(),
            b'"' => self.string().map(J::Str),
            b't' => self.lit("true", J::Bool(true)),
            b'f' => self.lit("false", J::Bool(false)),
            b'n' => self.lit("null", J::Null),
            _ => self.num(),
        }
    }
    fn lit(&mut self, s: &str, v: J) -> Option<J> {
        if self.b[self.i..].starts_with(s.as_bytes()) {
            self.i += s.len();
            Some(v)
        } else {
            None
        }
    }
    fn obj(&mut self) -> Option<J> {
        self.i += 1;
        let mut m = BTreeMap::new();
        self.ws();
        if self.peek() == b'}' {
            self.i += 1;
            return Some(J::Obj(m));
        }
        loop {
            self.ws();
            let k = self.string()?;
            self.ws();
            if self.peek() != b':' {
                return None;
            }
            self.i += 1;
            let v = self.val()?;
            m.insert(k, v);
            self.ws();
            match self.peek() {
                b',' => {
                    self.i += 1;
                }
                b'}' => {
                    self.i += 1;
                    return Some(J::Obj(m));
                }
                _ => return None,
            }
        }
    }
    fn arr(&mut self) -> Option<J> {
        self.i += 1;
        let mut a = Vec::new();
        self.ws();
        if self.peek() == b']' {
            self.i += 1;
            return Some(J::Arr(a));
        }
        loop {
            a.push(self.val()?);
            self.ws();
            match self.peek() {
                b',' => {
                    self.i += 1;
                }
                b']' => {
                    self.i += 1;
                    return Some(J::Arr(a));
                }
                _ => return None,
            }
        }
    }
    fn string(&mut self) -> Option<String> {
        if self.peek() != b'"' {
            return None;
        }
        self.i += 1;
        let mut s = String::new();
        while self.i < self.b.len() {
            let c = self.b[self.i];
            self.i += 1;
            match c {
                b'"' => return Some(s),
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    match e {
                        b'n' => s.push('\n'),
                        b't' => s.push('\t'),
                        b'r' => s.push('\r'),
                        b'"' => s.push('"'),
                        b'\\' => s.push('\\'),
                        b'/' => s.push('/'),
                        b'u' => {
                            if self.i + 4 > self.b.len() {
                                return None;
                            }
                            let h = std::str::from_utf8(&self.b[self.i..self.i + 4]).ok()?;
                            let cp = u32::from_str_radix(h, 16).ok()?;
                            self.i += 4;
                            s.push(char::from_u32(cp).unwrap_or('\u{fffd}'));
                        }
                        _ => return None,
                    }
                }
                _ => {
                    // utf8 passthrough
                    if c < 0x80 {
                        s.push(c as char);
                    } else {
                        // collect continuation bytes
                        let start = self.i - 1;
                        let mut end = self.i;
                        while end < self.b.len() && self.b[end] & 0xC0 == 0x80 {
                            end += 1;
                        }
                        s.push_str(std::str::from_utf8(&self.b[start..end]).ok()?);
                        self.i = end;
                    }
                }
            }
        }
        None
    }
    fn num(&mut self) -> Option<J> {
        let s = self.i;
        while self.i < self.b.len()
            && matches!(
                self.b[self.i],
                b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E'
            )
        {
            self.i += 1;
        }
        std::str::from_utf8(&self.b[s..self.i])
            .ok()?
            .parse()
            .ok()
            .map(J::Num)
    }
}

pub fn parse_json(text: &str) -> Option<J> {
    P {
        b: text.as_bytes(),
        i: 0,
    }
    .val()
}

// --- Insomnia model ---
#[derive(Debug, Clone, PartialEq)]
pub enum ResType {
    Workspace,
    Request,
    RequestGroup,
    Environment,
    ApiSpec,
    CookieJar,
    UnitTestSuite,
    UnitTest,
    Other,
}

impl ResType {
    fn parse(s: &str) -> Self {
        match s {
            "workspace" => Self::Workspace,
            "request" => Self::Request,
            "request_group" => Self::RequestGroup,
            "environment" => Self::Environment,
            "api_spec" => Self::ApiSpec,
            "cookie_jar" => Self::CookieJar,
            "unit_test_suite" => Self::UnitTestSuite,
            "unit_test" => Self::UnitTest,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Resource {
    pub ty: ResType,
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub method: Option<String>,
    pub url: Option<String>,
}

/// Extract resources from an Insomnia export.
pub fn parse_export(text: &str) -> Vec<Resource> {
    let Some(j) = parse_json(text) else {
        return vec![];
    };
    let Some(arr) = j.get("resources").and_then(|r| r.as_arr()) else {
        return vec![];
    };
    arr.iter()
        .filter_map(|r| {
            let ty = r.get("_type")?.as_str()?;
            Some(Resource {
                ty: ResType::parse(ty),
                id: r
                    .get("_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                name: r
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                parent_id: r.get("parentId").and_then(|v| v.as_str()).map(String::from),
                method: r.get("method").and_then(|v| v.as_str()).map(String::from),
                url: r.get("url").and_then(|v| v.as_str()).map(String::from),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_basic() {
        let j = parse_json(r#"{"a":1,"b":[true,null,"x"],"c":{"d":"e"}}"#).unwrap();
        assert_eq!(j.get("a"), Some(&J::Num(1.0)));
        assert_eq!(j.get("b").unwrap().as_arr().unwrap().len(), 3);
        assert_eq!(j.get("c").unwrap().get("d").unwrap().as_str(), Some("e"));
    }

    #[test]
    fn json_escapes() {
        let j = parse_json(r#"{"s":"a\nbé"}"#).unwrap();
        assert_eq!(j.get("s").unwrap().as_str(), Some("a\nbé"));
    }

    #[test]
    fn insomnia_export() {
        let t = r#"{"_type":"export","__export_format":4,"resources":[
            {"_id":"w1","_type":"workspace","name":"My WS","parentId":null},
            {"_id":"r1","_type":"request","name":"Get Users","parentId":"w1","method":"GET","url":"https://api.example.com/u"},
            {"_id":"e1","_type":"environment","name":"Base","parentId":"w1"}
        ]}"#;
        let rs = parse_export(t);
        assert_eq!(rs.len(), 3);
        assert_eq!(rs[1].ty, ResType::Request);
        assert_eq!(rs[1].method.as_deref(), Some("GET"));
    }
}

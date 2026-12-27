// Калькулятор выражений: + - * / % **, скобки, унарные - + ~, битовые & | ^ << >>.

struct Parser<'a> {
    s: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.s.len() {
            match self.s[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.s.get(self.pos).copied()
    }

    fn starts_with(&mut self, pat: &[u8]) -> bool {
        self.skip_ws();
        self.s[self.pos..].starts_with(pat)
    }

    fn parse_or(&mut self) -> Result<i64, &'static str> {
        let mut v = self.parse_xor()?;
        while self.peek() == Some(b'|') {
            self.pos += 1;
            let r = self.parse_xor()?;
            v |= r;
        }
        Ok(v)
    }

    fn parse_xor(&mut self) -> Result<i64, &'static str> {
        let mut v = self.parse_and()?;
        while self.peek() == Some(b'^') {
            self.pos += 1;
            let r = self.parse_and()?;
            v ^= r;
        }
        Ok(v)
    }

    fn parse_and(&mut self) -> Result<i64, &'static str> {
        let mut v = self.parse_shift()?;
        while self.peek() == Some(b'&') {
            self.pos += 1;
            let r = self.parse_shift()?;
            v &= r;
        }
        Ok(v)
    }

    fn parse_shift(&mut self) -> Result<i64, &'static str> {
        let mut v = self.parse_add()?;
        loop {
            if self.starts_with(b"<<") {
                self.pos += 2;
                let r = self.parse_add()?;
                if !(0..64).contains(&r) {
                    return Err("bad shift");
                }
                v = v.checked_shl(r as u32).ok_or("overflow")?;
            } else if self.starts_with(b">>") {
                self.pos += 2;
                let r = self.parse_add()?;
                if !(0..64).contains(&r) {
                    return Err("bad shift");
                }
                v = v.checked_shr(r as u32).ok_or("overflow")?;
            } else {
                break;
            }
        }
        Ok(v)
    }

    fn parse_add(&mut self) -> Result<i64, &'static str> {
        let mut v = self.parse_mul()?;
        loop {
            match self.peek() {
                Some(b'+') => {
                    self.pos += 1;
                    let r = self.parse_mul()?;
                    v = v.checked_add(r).ok_or("overflow")?;
                }
                Some(b'-') => {
                    self.pos += 1;
                    let r = self.parse_mul()?;
                    v = v.checked_sub(r).ok_or("overflow")?;
                }
                _ => break,
            }
        }
        Ok(v)
    }

    fn parse_mul(&mut self) -> Result<i64, &'static str> {
        let mut v = self.parse_unary()?;
        loop {
            match self.peek() {
                Some(b'*') => {
                    if self.starts_with(b"**") {
                        break;
                    }
                    self.pos += 1;
                    let r = self.parse_unary()?;
                    v = v.checked_mul(r).ok_or("overflow")?;
                }
                Some(b'/') => {
                    self.pos += 1;
                    let r = self.parse_unary()?;
                    if r == 0 {
                        return Err("division by zero");
                    }
                    v = v.checked_div(r).ok_or("overflow")?;
                }
                Some(b'%') => {
                    self.pos += 1;
                    let r = self.parse_unary()?;
                    if r == 0 {
                        return Err("division by zero");
                    }
                    v = v.checked_rem(r).ok_or("overflow")?;
                }
                _ => break,
            }
        }
        Ok(v)
    }

    fn parse_unary(&mut self) -> Result<i64, &'static str> {
        match self.peek() {
            Some(b'-') => {
                self.pos += 1;
                let v = self.parse_unary()?;
                v.checked_neg().ok_or("overflow")
            }
            Some(b'+') => {
                self.pos += 1;
                self.parse_unary()
            }
            Some(b'~') => {
                self.pos += 1;
                Ok(!self.parse_unary()?)
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<i64, &'static str> {
        let base = self.parse_primary()?;
        if self.starts_with(b"**") {
            self.pos += 2;
            let exp = self.parse_unary()?;
            if exp < 0 {
                return Err("negative exponent");
            }
            if exp > u32::MAX as i64 {
                return Err("overflow");
            }
            base.checked_pow(exp as u32).ok_or("overflow")
        } else {
            Ok(base)
        }
    }

    fn parse_primary(&mut self) -> Result<i64, &'static str> {
        match self.peek() {
            Some(b'(') => {
                self.pos += 1;
                let v = self.parse_or()?;
                if self.peek() != Some(b')') {
                    return Err("missing ')'");
                }
                self.pos += 1;
                Ok(v)
            }
            Some(_) => self.parse_number(),
            None => Err("unexpected end of expression"),
        }
    }

    fn parse_number(&mut self) -> Result<i64, &'static str> {
        self.skip_ws();
        let start = self.pos;
        let mut base = 10u32;
        if self.pos + 1 < self.s.len() && self.s[self.pos] == b'0' {
            match self.s[self.pos + 1] {
                b'x' | b'X' => {
                    base = 16;
                    self.pos += 2;
                }
                b'b' | b'B' => {
                    base = 2;
                    self.pos += 2;
                }
                b'o' | b'O' => {
                    base = 8;
                    self.pos += 2;
                }
                _ => {}
            }
        }
        let digits_start = self.pos;
        let mut val: u64 = 0;
        while self.pos < self.s.len() {
            let d = match crate::textutil::digit_val(self.s[self.pos]) {
                Some(d) if d < base => d,
                _ => break,
            };
            val = val
                .checked_mul(base as u64)
                .and_then(|x| x.checked_add(d as u64))
                .ok_or("overflow")?;
            self.pos += 1;
        }
        if self.pos == digits_start {
            self.pos = start;
            return Err("expected number");
        }
        if val > i64::MAX as u64 {
            return Err("overflow");
        }
        Ok(val as i64)
    }
}

pub fn eval(expr: &str) -> Result<i64, &'static str> {
    let mut p = Parser {
        s: expr.as_bytes(),
        pos: 0,
    };
    let v = p.parse_or()?;
    p.skip_ws();
    if p.pos != p.s.len() {
        return Err("unexpected token");
    }
    Ok(v)
}

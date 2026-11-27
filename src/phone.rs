#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneError {
    Empty,
    TooShort,
    TooLong,
    InvalidDdd,
}

impl std::fmt::Display for PhoneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PhoneError::Empty => write!(f, "número vazio"),
            PhoneError::TooShort => write!(f, "número curto demais"),
            PhoneError::TooLong => write!(f, "número longo demais"),
            PhoneError::InvalidDdd => write!(f, "DDD inválido"),
        }
    }
}

impl std::error::Error for PhoneError {}

/// Normaliza para o formato E.164 brasileiro sem o `+`: `55` + DDD + número.
///
/// Aceita `(61) 99999-9999`, `61999999999`, `+55 61 99999-9999` e `5561999999999`.
pub fn normalize(input: &str) -> Result<String, PhoneError> {
    let mut digits: String = input.chars().filter(char::is_ascii_digit).collect();

    if digits.is_empty() {
        return Err(PhoneError::Empty);
    }

    while digits.starts_with('0') {
        digits.remove(0);
    }

    let local = if digits.starts_with("55") && (digits.len() == 12 || digits.len() == 13) {
        &digits[2..]
    } else {
        digits.as_str()
    };

    if local.len() < 10 {
        return Err(PhoneError::TooShort);
    }
    if local.len() > 11 {
        return Err(PhoneError::TooLong);
    }

    let ddd: u8 = local[..2].parse().map_err(|_| PhoneError::InvalidDdd)?;
    if !(11..=99).contains(&ddd) {
        return Err(PhoneError::InvalidDdd);
    }

    Ok(format!("55{local}"))
}

/// Compara dois números já normalizados tolerando a diferença do nono dígito
/// dos celulares brasileiros (`5561982891277` × `556182891277`).
pub fn equivalent(a: &str, b: &str) -> bool {
    let a: String = a.chars().filter(char::is_ascii_digit).collect();
    let b: String = b.chars().filter(char::is_ascii_digit).collect();

    if a == b {
        return true;
    }

    let (short, long) = if a.len() < b.len() { (&a, &b) } else { (&b, &a) };

    long.len() == 13
        && short.len() == 12
        && long.starts_with("55")
        && short.starts_with("55")
        && long.as_bytes()[4] == b'9'
        && long[..4] == short[..4]
        && long[5..] == short[4..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aceita_formatos_comuns() {
        assert_eq!(normalize("(61) 99999-9999").unwrap(), "5561999999999");
        assert_eq!(normalize("61999999999").unwrap(), "5561999999999");
        assert_eq!(normalize("+55 61 99999-9999").unwrap(), "5561999999999");
        assert_eq!(normalize("5561999999999").unwrap(), "5561999999999");
    }

    #[test]
    fn aceita_fixo() {
        assert_eq!(normalize("(61) 3333-4444").unwrap(), "556133334444");
    }

    #[test]
    fn remove_zeros_a_esquerda() {
        assert_eq!(normalize("061999999999").unwrap(), "5561999999999");
    }

    #[test]
    fn rejeita_curtos_e_longos() {
        assert_eq!(normalize("9999"), Err(PhoneError::TooShort));
        assert_eq!(normalize("55619999999999"), Err(PhoneError::TooLong));
    }

    #[test]
    fn rejeita_ddd_invalido() {
        // DDD 10 não existe (os válidos começam em 11).
        assert_eq!(normalize("10999999999"), Err(PhoneError::InvalidDdd));
    }

    #[test]
    fn tolera_nono_digito() {
        assert!(equivalent("5561982891277", "556182891277"));
        assert!(equivalent("556182891277", "5561982891277"));
        assert!(!equivalent("5561982891277", "5561982891278"));
        assert!(equivalent("556133334444", "556133334444"));
    }
}

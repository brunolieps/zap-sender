use std::collections::HashSet;

use crate::phone;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contact {
    pub name: Option<String>,
    pub phone: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidContact {
    pub raw: String,
    pub reason: String,
}

#[derive(Debug, Default)]
pub struct ParsedList {
    pub contacts: Vec<Contact>,
    pub invalid: Vec<InvalidContact>,
    pub duplicates: usize,
}

pub fn parse(input: &str) -> ParsedList {
    let mut parsed = ParsedList::default();
    let mut seen = HashSet::new();
    let mut lines = input.lines().peekable();

    // CSVs exportados por planilhas costumam vir com cabeçalho.
    if let Some(first) = lines.peek() {
        let lower = first.to_lowercase();
        let has_name = lower.contains("nome") || lower.contains("name");
        let has_phone = lower.contains("numero")
            || lower.contains("número")
            || lower.contains("telefone")
            || lower.contains("celular")
            || lower.contains("phone");
        if has_name && has_phone {
            lines.next();
        }
    }

    for line in lines {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        match parse_line(line) {
            Ok(contact) => {
                if seen.insert(contact.phone.clone()) {
                    parsed.contacts.push(contact);
                } else {
                    parsed.duplicates += 1;
                }
            }
            Err((raw, reason)) => parsed.invalid.push(InvalidContact { raw, reason }),
        }
    }

    parsed
}

fn parse_line(line: &str) -> Result<Contact, (String, String)> {
    let parts: Vec<&str> = line
        .split([',', ';', '\t'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();

    if parts.is_empty() {
        return Err((line.to_owned(), "linha vazia".to_owned()));
    }

    let mut phone_index = 0;
    for (index, part) in parts.iter().enumerate() {
        if digit_count(part) > digit_count(parts[phone_index]) {
            phone_index = index;
        }
    }

    let phone = phone::normalize(parts[phone_index])
        .map_err(|err| (line.to_owned(), err.to_string()))?;

    let name = parts
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != phone_index)
        .map(|(_, part)| *part)
        .collect::<Vec<_>>()
        .join(" ");
    let name = name.trim();
    let name = if name.is_empty() {
        None
    } else {
        Some(name.to_owned())
    };

    Ok(Contact { name, phone })
}

fn digit_count(value: &str) -> usize {
    value.chars().filter(char::is_ascii_digit).count()
}

/// Remove da lista quem pediu para não receber mensagens.
pub fn without_opt_outs(contacts: &[Contact], opt_outs: &HashSet<String>) -> Vec<Contact> {
    contacts
        .iter()
        .filter(|contact| !opt_outs.contains(&contact.phone))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_nome_e_numero() {
        let parsed = parse("Maria, (61) 99999-9999");
        assert_eq!(parsed.contacts.len(), 1);
        assert_eq!(parsed.contacts[0].name.as_deref(), Some("Maria"));
        assert_eq!(parsed.contacts[0].phone, "5561999999999");
    }

    #[test]
    fn aceita_numero_primeiro() {
        let parsed = parse("61999999999, João");
        assert_eq!(parsed.contacts[0].name.as_deref(), Some("João"));
    }

    #[test]
    fn remove_duplicados() {
        let parsed = parse("61999999999\n(61) 99999-9999");
        assert_eq!(parsed.contacts.len(), 1);
        assert_eq!(parsed.duplicates, 1);
    }

    #[test]
    fn ignora_cabecalho_csv() {
        let parsed = parse("nome,telefone\nMaria, 61999999999");
        assert_eq!(parsed.contacts.len(), 1);
        assert_eq!(parsed.invalid.len(), 0);
    }

    #[test]
    fn separa_invalidos() {
        let parsed = parse("123\nMaria, 61999999999");
        assert_eq!(parsed.contacts.len(), 1);
        assert_eq!(parsed.invalid.len(), 1);
    }

    #[test]
    fn ignora_comentarios_e_linhas_vazias() {
        let parsed = parse("# lista\n\n61999999999");
        assert_eq!(parsed.contacts.len(), 1);
    }

    #[test]
    fn remove_opt_outs() {
        let parsed = parse("Maria, 61999999999\nJoão, 5561888888888");
        let opt_outs = HashSet::from(["5561888888888".to_owned()]);
        let allowed = without_opt_outs(&parsed.contacts, &opt_outs);
        assert_eq!(allowed.len(), 1);
        assert_eq!(allowed[0].name.as_deref(), Some("Maria"));
    }
}

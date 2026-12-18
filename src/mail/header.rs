use mail_builder::headers::address::Address;
use mail_builder::headers::content_type::ContentType;
use mail_builder::headers::text::Text;
use mail_builder::headers::Header;

use super::MailError;

pub(super) fn push_text_header(raw: &mut String, name: &str, value: &str) -> Result<(), MailError> {
    reject_header_newlines(name, value)?;
    if value.is_ascii() {
        push_plain_header(raw, name, value);
        return Ok(());
    }
    push_encoded_header(raw, name, &Text::new(value));
    Ok(())
}

pub(super) fn push_address_header(
    raw: &mut String,
    name: &str,
    addresses: &[String],
) -> Result<(), MailError> {
    if addresses.is_empty() {
        return Ok(());
    }
    let joined = addresses.join(", ");
    reject_header_newlines(name, &joined)?;
    if joined.is_ascii() {
        push_plain_header(raw, name, &joined);
        return Ok(());
    }
    let list = Address::new_list(addresses.iter().map(|address| mailbox(address)).collect());
    push_encoded_header(raw, name, &list);
    Ok(())
}

pub(super) fn push_parameter_header(
    raw: &mut String,
    name: &str,
    value: &str,
    parameter: (&str, &str),
) -> Result<(), MailError> {
    let (parameter_name, parameter_value) = parameter;
    reject_header_newlines(name, value)?;
    reject_header_newlines(name, parameter_value)?;
    if parameter_value.is_ascii() {
        let quoted = parameter_value.replace('\\', "\\\\").replace('"', "\\\"");
        push_plain_header(
            raw,
            name,
            &format!("{value}; {parameter_name}=\"{quoted}\""),
        );
        return Ok(());
    }
    let header = ContentType::new(value).attribute(parameter_name, parameter_value);
    push_encoded_header(raw, name, &header);
    Ok(())
}

fn mailbox(address: &str) -> Address<'_> {
    match (address.rfind('<'), address.rfind('>')) {
        (Some(start), Some(end)) if start < end => Address::new_address(
            display_name(&address[..start]),
            address[start + 1..end].trim(),
        ),
        _ => Address::new_address(None::<String>, address.trim()),
    }
}

fn display_name(phrase: &str) -> Option<String> {
    let phrase = phrase.trim();
    let name = match phrase
        .strip_prefix('"')
        .and_then(|quoted| quoted.strip_suffix('"'))
    {
        Some(quoted) => quoted.replace("\\\"", "\"").replace("\\\\", "\\"),
        None => phrase.to_string(),
    };
    (!name.is_empty()).then_some(name)
}

fn push_plain_header(raw: &mut String, name: &str, value: &str) {
    raw.push_str(name);
    raw.push_str(": ");
    raw.push_str(value);
    raw.push_str("\r\n");
}

fn push_encoded_header(raw: &mut String, name: &str, value: &impl Header) {
    let mut line = format!("{name}: ").into_bytes();
    let column = line.len();
    value.write_header(&mut line, column);
    raw.push_str(&String::from_utf8_lossy(&line));
}

pub(super) fn reject_header_newlines(name: &str, value: &str) -> Result<(), MailError> {
    if value.contains('\n') || value.contains('\r') {
        return Err(MailError::InvalidInput(format!(
            "{name} header cannot contain newlines"
        )));
    }
    Ok(())
}

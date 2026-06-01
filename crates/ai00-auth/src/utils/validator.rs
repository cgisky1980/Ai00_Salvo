pub fn is_valid_email(email: &str) -> bool {
    email.contains('@') && email.split('@').nth(1).map(|d| d.contains('.')).unwrap_or(false)
}

pub fn is_valid_password(password: &str) -> bool {
    if password.len() < 8 {
        return false;
    }
    let has_letter = password.chars().any(|c| c.is_alphabetic());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    has_letter && has_digit
}

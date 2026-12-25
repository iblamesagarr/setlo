pub mod core;
pub mod ui;

pub fn app_name() -> &'static str {
    "Setlo"
}

#[cfg(test)]
mod tests {
    use super::app_name;

    #[test]
    fn returns_app_name() {
        assert_eq!(app_name(), "Setlo");
    }
}

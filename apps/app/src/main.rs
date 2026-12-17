//! MusicMate app: placeholder created by task T0.1.
#![forbid(unsafe_code)]

fn greeting() -> &'static str {
    "MusicMate app placeholder"
}

fn main() {
    println!("{}", greeting());
}

#[cfg(test)]
mod tests {
    #[test]
    fn greeting_names_the_app() {
        assert!(super::greeting().contains("app"));
    }
}

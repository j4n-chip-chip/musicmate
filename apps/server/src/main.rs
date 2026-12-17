//! MusicMate server: placeholder created by task T0.1.
#![forbid(unsafe_code)]

fn greeting() -> &'static str {
    "MusicMate server placeholder"
}

fn main() {
    println!("{}", greeting());
}

#[cfg(test)]
mod tests {
    #[test]
    fn greeting_names_the_app() {
        assert!(super::greeting().contains("server"));
    }
}

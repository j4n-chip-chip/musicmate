//! Server settings, read only from environment variables (secrets never live in code).

use std::net::SocketAddr;

/// What is wrong with the settings.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ConfigError {
    /// A required variable is not set.
    #[error("missing setting {0}: set this environment variable (see apps/server/.env.example)")]
    Missing(&'static str),
    /// A variable is set but cannot be used.
    #[error("bad setting {0}: {1}")]
    Bad(&'static str, String),
}

/// Everything the server needs to start.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// PostgreSQL connection, `DATABASE_URL`.
    pub database_url: String,
    /// Where uploads go, `STORAGE_URL`: `s3://bucket` (S3 keys from the
    /// usual `AWS_*` variables) or `file:///folder` for local testing.
    pub storage_url: String,
    /// Address to listen on, `BIND_ADDR` (default `0.0.0.0:8080`).
    pub bind: SocketAddr,
    /// Requests per minute from one address, `RATE_LIMIT_PER_MINUTE` (default 60).
    pub rate_per_minute: u32,
    /// Brevo's key and the address login codes are sent from,
    /// `BREVO_API_KEY` and `MAIL_FROM`. Without them nobody can sign in.
    pub mail: Option<(String, String)>,
    /// Scan pages a month on the free plan, `FREE_PAGES_PER_MONTH` (default 3).
    pub free_pages: i32,
    /// Scan pages a month on Plus, `PLUS_PAGES_PER_MONTH` (default 100).
    pub plus_pages: i32,
    /// The scanner worker, `RECOGNIZER_URL` (like `http://audiveris:8000`).
    /// Without it, scan jobs fail with a clear message.
    pub recognizer_url: Option<String>,
    /// Header in which the host's proxy puts the visitor's address,
    /// `CLIENT_IP_HEADER`. Leave it out when there is no proxy: visitors
    /// could then write any address in it.
    pub client_ip_header: Option<String>,
}

impl Config {
    /// Read the settings with `get` (the environment in `main`).
    ///
    /// ```
    /// use musicmate_server::config::{Config, ConfigError};
    /// let err = Config::from_vars(|_| None).unwrap_err();
    /// assert_eq!(err, ConfigError::Missing("DATABASE_URL"));
    /// ```
    pub fn from_vars(get: impl Fn(&str) -> Option<String>) -> Result<Config, ConfigError> {
        let need = |name: &'static str| {
            get(name)
                .filter(|v| !v.trim().is_empty())
                .ok_or(ConfigError::Missing(name))
        };
        let database_url = need("DATABASE_URL")?;
        let storage_url = need("STORAGE_URL")?;
        if !(storage_url.starts_with("s3://") || storage_url.starts_with("file://")) {
            return Err(ConfigError::Bad(
                "STORAGE_URL",
                "must start with s3:// or file://".into(),
            ));
        }
        let bind = get("BIND_ADDR")
            .unwrap_or_else(|| "0.0.0.0:8080".into())
            .parse()
            .map_err(|e| ConfigError::Bad("BIND_ADDR", format!("{e}")))?;
        let number = |name: &'static str, default: u32| match get(name) {
            None => Ok(default),
            Some(v) => v
                .parse::<u32>()
                .ok()
                .filter(|n| *n > 0 && *n < 1_000_000)
                .ok_or_else(|| ConfigError::Bad(name, "must be a whole number above 0".into())),
        };
        let pages =
            |name, default| number(name, default).map(|n| i32::try_from(n).unwrap_or(i32::MAX));
        let set = |name| get(name).filter(|v| !v.trim().is_empty());
        let mail = match (set("BREVO_API_KEY"), set("MAIL_FROM")) {
            (Some(key), Some(from)) => Some((key, from)),
            (None, None) => None,
            (None, _) => return Err(ConfigError::Missing("BREVO_API_KEY")),
            (_, None) => return Err(ConfigError::Missing("MAIL_FROM")),
        };
        Ok(Config {
            database_url,
            storage_url,
            bind,
            rate_per_minute: number("RATE_LIMIT_PER_MINUTE", 60)?,
            mail,
            free_pages: pages("FREE_PAGES_PER_MONTH", 3)?,
            plus_pages: pages("PLUS_PAGES_PER_MONTH", 100)?,
            recognizer_url: get("RECOGNIZER_URL").filter(|u| !u.trim().is_empty()),
            client_ip_header: get("CLIENT_IP_HEADER").filter(|h| !h.trim().is_empty()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |k| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn good_settings_and_defaults() {
        let c = Config::from_vars(vars(&[
            ("DATABASE_URL", "postgres://x"),
            ("STORAGE_URL", "s3://b"),
        ]));
        let c = c.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((c.bind.port(), c.rate_per_minute), (8080, 60));
    }

    #[test]
    fn each_problem_names_its_setting() {
        let db = ("DATABASE_URL", "postgres://x");
        assert_eq!(
            Config::from_vars(vars(&[db])),
            Err(ConfigError::Missing("STORAGE_URL"))
        );
        let bad = |extra: (&'static str, &'static str)| match Config::from_vars(vars(&[
            db,
            ("STORAGE_URL", "file:///tmp/x"),
            extra,
        ])) {
            Err(ConfigError::Bad(name, _)) => name,
            other => panic!("{other:?}"),
        };
        assert_eq!(bad(("BIND_ADDR", "nowhere")), "BIND_ADDR");
        assert_eq!(
            Config::from_vars(vars(&[
                db,
                ("STORAGE_URL", "file:///tmp/x"),
                ("MAIL_FROM", "a@example.com")
            ])),
            Err(ConfigError::Missing("BREVO_API_KEY"))
        );
        assert_eq!(bad(("RATE_LIMIT_PER_MINUTE", "0")), "RATE_LIMIT_PER_MINUTE");
        assert_eq!(
            Config::from_vars(vars(&[db, ("STORAGE_URL", "ftp://x")])).map(|_| ()),
            Err(ConfigError::Bad(
                "STORAGE_URL",
                "must start with s3:// or file://".into()
            ))
        );
    }
}

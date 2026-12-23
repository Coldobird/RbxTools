//! Steam's saved accounts, `config\loginusers.vdf`. Only ever read.

use std::path::Path;

/// One saved account: its settings, as Steam wrote them.
type Account = Vec<(String, String)>;

/// Whether the account Steam signs in with next is saved in Offline Mode.
/// Other accounts' settings don't count.
pub fn starts_offline(steam_folder: &Path) -> bool {
    std::fs::read_to_string(steam_folder.join("config").join("loginusers.vdf")).is_ok_and(|text| wants_offline_mode(&text))
}

fn wants_offline_mode(text: &str) -> bool {
    let accounts = accounts(text);
    let current = match accounts.as_slice() {
        [only] => Some(only),
        several => several.iter().find(|account| is_on(account, "MostRecent")),
    };
    current.is_some_and(|account| is_on(account, "WantsOfflineMode"))
}

fn is_on(account: &Account, setting: &str) -> bool {
    account.iter().any(|(key, value)| key.eq_ignore_ascii_case(setting) && value == "1")
}

/// The accounts in `text`: `"users" { "<id>" { "<setting>" "<value>" … } … }`.
fn accounts(text: &str) -> Vec<Account> {
    let mut accounts: Vec<Account> = Vec::new();
    let mut depth = 0;
    let mut key: Option<String> = None;
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        match character {
            '{' => {
                depth += 1;
                key = None;
                if depth == 2 {
                    accounts.push(Vec::new());
                }
            }
            '}' => {
                depth -= 1;
                key = None;
            }
            '"' => {
                let mut token = String::new();
                while let Some(character) = characters.next() {
                    match character {
                        '"' => break,
                        '\\' => token.extend(characters.next()),
                        _ => token.push(character),
                    }
                }
                match key.take() {
                    None => key = Some(token),
                    Some(key) if depth == 2 => accounts.last_mut().expect("inside an account").push((key, token)),
                    Some(_) => {}
                }
            }
            _ => {}
        }
    }
    accounts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: u32, most_recent: bool, offline: bool) -> String {
        format!(
            "\t\"{id}\"\n\t{{\n\t\t\"PersonaName\"\t\t\"a \\\" }} b\"\n\t\t\"WantsOfflineMode\"\t\t\"{}\"\n\t\t\"MostRecent\"\t\t\"{}\"\n\t}}\n",
            offline as u8, most_recent as u8
        )
    }

    fn users(accounts: &[String]) -> String {
        format!("\"users\"\n{{\n{}}}\n", accounts.concat())
    }

    #[test]
    fn only_the_account_in_use_counts() {
        assert!(!wants_offline_mode(&users(&[account(1, false, true), account(2, true, false)])));
        assert!(wants_offline_mode(&users(&[account(1, false, false), account(2, true, true)])));
        assert!(!wants_offline_mode(&users(&[account(1, false, true), account(2, false, true)])));
    }

    #[test]
    fn a_single_account_needs_no_mark() {
        assert!(wants_offline_mode(&users(&[account(1, false, true)])));
        assert!(!wants_offline_mode(&users(&[account(1, false, false)])));
    }

    #[test]
    fn damaged_files_never_count_as_offline() {
        for text in ["", "}", "\"users\"", "}{\"WantsOfflineMode\" \"1\"", "\"WantsOfflineMode\" \"1\""] {
            assert!(!wants_offline_mode(text), "{text}");
        }
    }
}

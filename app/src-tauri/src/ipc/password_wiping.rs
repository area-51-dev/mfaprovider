//! Every command that takes a password, a secret, a link or the base64 of a file or photo that may
//! hold a seed as a `String` wraps it in `Zeroizing` at once, so the copy made by deserialising
//! the call is wiped when it is dropped (TASK-0013, F-05, F-28).

const COMMANDS: &str = include_str!("commands.rs");

const SECRET_NAMES: [&str; 11] = [
    "password",
    "current",
    "replacement",
    "device_password",
    "export_password",
    "new_password",
    "sync_password",
    "secret",
    "text",
    "image",
    "file",
];

fn commands(source: &str) -> impl Iterator<Item = &str> {
    source.split("#[tauri::command]").skip(1)
}

fn name_of(command: &str) -> &str {
    command
        .split("fn ")
        .nth(1)
        .and_then(|rest| rest.split(['(', '<']).next())
        .unwrap_or("?")
}

fn unwiped(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for command in commands(source) {
        let signature = command.split(") ->").next().unwrap_or(command);
        for name in SECRET_NAMES {
            let takes_string = signature.contains(&format!(" {name}: String"))
                || signature.contains(&format!("({name}: String"));
            let wrapped = command.contains(&format!("Zeroizing::new({name})"));
            if takes_string && !wrapped {
                found.push(format!("{}({name})", name_of(command)));
            }
        }
    }
    found
}

#[test]
fn a_secret_taken_as_a_string_is_wrapped_before_use() {
    assert_eq!(unwiped(COMMANDS), Vec::<String>::new());
}

#[test]
fn the_check_catches_a_string_that_is_not_wrapped() {
    let careless = "#[tauri::command]
pub async fn sync_x(sync_password: String) -> u8 { 0 }
                    #[tauri::command]
pub async fn import_x(
    file: String,
) -> u8 { 0 }
                    #[tauri::command]
pub async fn fine(
    image: String,
) -> u8 { let image = Zeroizing::new(image); 0 }";
    assert_eq!(
        unwiped(careless),
        ["sync_x(sync_password)", "import_x(file)"]
    );
}

#[test]
fn the_check_sees_the_commands_that_take_passwords() {
    let with_passwords = commands(COMMANDS)
        .filter(|command| command.contains("password: String"))
        .count();
    assert!(with_passwords >= 5, "found {with_passwords}");
}

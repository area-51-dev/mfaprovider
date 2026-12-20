//! Every command that takes a password as a `String` wraps it in `Zeroizing` at once, so the
//! copy made by deserialising the call is wiped when it is dropped (TASK-0013, F-05).

const COMMANDS: &str = include_str!("commands.rs");

const PASSWORD_NAMES: [&str; 6] = [
    "password",
    "current",
    "replacement",
    "device_password",
    "new_password",
    "secret",
];

fn commands() -> impl Iterator<Item = &'static str> {
    COMMANDS.split("#[tauri::command]").skip(1)
}

fn name_of(command: &str) -> &str {
    command
        .split("fn ")
        .nth(1)
        .and_then(|rest| rest.split(['(', '<']).next())
        .unwrap_or("?")
}

#[test]
fn a_password_taken_as_a_string_is_wrapped_before_use() {
    let mut unwiped = Vec::new();
    for command in commands() {
        let signature = command.split(") ->").next().unwrap_or(command);
        for name in PASSWORD_NAMES {
            let takes_string = signature.contains(&format!(" {name}: String"))
                || signature.contains(&format!("({name}: String"));
            let wrapped = command.contains(&format!("Zeroizing::new({name})"));
            if takes_string && !wrapped {
                unwiped.push(format!("{}({name})", name_of(command)));
            }
        }
    }
    assert_eq!(unwiped, Vec::<String>::new());
}

#[test]
fn the_check_sees_the_commands_that_take_passwords() {
    let with_passwords = commands()
        .filter(|command| command.contains("password: String"))
        .count();
    assert!(with_passwords >= 5, "found {with_passwords}");
}

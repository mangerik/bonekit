"""The stand-in agent says in one line why it ends, so that the editor shows it."""
f = 'editor/examples/stand_in.rs'; s = open(f, encoding='utf8', newline='').read(); a = 'fn main() {'; assert s.count(a) == 1
open(f, 'w', encoding='utf8', newline='').write(s.replace(a, a + '\n    std::panic::set_hook(Box::new(|i| eprintln!("{}", i.to_string().replace(char::is_control, " "))));'))

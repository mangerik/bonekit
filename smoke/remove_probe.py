"""The end of one test of draw.rs: its folder is removed in the moment in which the editor puts unsaved work aside."""
f = 'editor/tests/draw.rs'; s = open(f, encoding='utf8').read()
a = '    own::remove(folder.parent().unwrap()).unwrap();\n'; i = s.index(a, s.index('fn says_what_cannot_hold_before_it_breaks'))
new = '''    // Many times: one more stroke, a rest, the frame that puts the work aside, and the removal a little later each time.
    let all = folder.parent().unwrap().to_path_buf();
    let keep: Vec<(std::path::PathBuf, Vec<u8>)> = std::fs::read_dir(&folder).unwrap().flatten().filter(|e| e.path().is_file()).map(|e| (e.path(), std::fs::read(e.path()).unwrap())).collect();
    let closed = std::env::var_os("QUIET").is_some();
    let names = || -> Vec<String> { std::fs::read_dir(&folder).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default() };
    for n in 0..60u64 {
        if closed {
            std::fs::create_dir_all(&folder).unwrap();
        } else {
            window.key(Key::R);
            pull(&mut window, head, vec2(20.0 + n as f32, 30.0), Modifiers::NONE);
            std::thread::sleep(std::time::Duration::from_millis(1050));
            window.run(1);
        }
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_micros(n * 40) { std::hint::spin_loop(); }
        let had = names().iter().any(|n| n.contains(".unsaved"));
        let went = std::fs::remove_dir_all(&all);
        std::thread::sleep(std::time::Duration::from_millis(60));
        eprintln!("REMOVED {} had {had} later {:?}", went.map_or_else(|e| e.to_string(), |()| "ok".into()), names());
        std::fs::create_dir_all(&folder).unwrap();
        for (file, bytes) in &keep { std::fs::write(file, bytes).unwrap(); }
    }
    own::remove(&all).unwrap();
'''
open(f, 'w', encoding='utf8').write(s[:i] + new + s[i + len(a):])

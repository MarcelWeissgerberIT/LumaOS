//! Host-only test adapter. Compile with rustc --edition 2021 --test.
//! No host code is included in the freestanding kernel.
#![cfg(test)]

mod rust_compiler;
#[allow(dead_code)]
mod utf8;

mod memory {
    pub unsafe fn byte(p: u64) -> u64 {
        (p as *const u8).read() as u64
    }
    pub unsafe fn put(p: u64, x: u64) {
        (p as *mut u8).write(x as u8);
    }
    pub unsafe fn read(p: u64) -> u64 {
        u64::from_le((p as *const u64).read_unaligned())
    }
    pub unsafe fn write(p: u64, x: u64) {
        (p as *mut u64).write_unaligned(x.to_le());
    }
}
mod vault {
    pub fn clear(p: u64, n: u64) {
        unsafe { (p as *mut u8).write_bytes(0, n as usize) }
    }
    pub fn copy(dst: u64, src: u64, n: u64) {
        unsafe { std::ptr::copy_nonoverlapping(src as *const u8, dst as *mut u8, n as usize) }
    }
}
mod paint {
    pub fn div(a: u64, b: u64) -> u64 {
        a / b
    }
}

fn project(files: &[(&str, &str)], selected: usize) -> (u64, String) {
    let mut records = vec![0u8; files.len() * 4224];
    for (record, (name, src)) in records.chunks_mut(4224).zip(files) {
        record[16..24].copy_from_slice(&(src.len() as u64).to_le_bytes());
        record[32..32 + name.len()].copy_from_slice(name.as_bytes());
        let n = src.len().min(4096);
        record[128..128 + n].copy_from_slice(&src.as_bytes()[..n]);
    }
    let before = records.clone();
    let mut work = vec![0xa5u8; 131072 + 32];
    let mut out = [0x55u8; 640 + 32];
    let code = rust_compiler::run(
        records.as_ptr() as u64,
        files.len() as u64,
        selected as u64,
        work[16..].as_mut_ptr() as u64,
        out[16..].as_mut_ptr() as u64,
    );
    assert_eq!(before, records);
    assert_eq!(work[..16], [0xa5; 16]);
    assert_eq!(work[131088..], [0xa5; 16]);
    assert!(work[16..131088].iter().all(|&b| b == 0));
    assert_eq!(out[..16], [0x55; 16]);
    assert_eq!(out[656..], [0x55; 16]);
    let mut lines = Vec::new();
    for row in out[16..656].chunks_exact(64) {
        let len = row.iter().position(|&b| b == 0).unwrap();
        assert!(row[len..].iter().all(|&b| b == 0));
        lines.push(std::str::from_utf8(&row[..len]).unwrap());
    }
    (code, lines.join("\n").trim_end_matches('\n').to_string())
}
fn program(src: &str) -> (u64, String) {
    project(&[("main.rs", src)], 0)
}
fn success(src: &str, expected: &str) {
    assert_eq!(program(src), (0, expected.to_string()), "{src}");
}

#[test]
fn expressions_and_format() {
    success(
        r#"fn main() {
        let x = 2 + 3 * 4;
        let y: i32 = (x - 2) / 3;
        print!("{{{x}}} ");
        println!("{} {y} {} {}", -x % 5, y > 3, !true);
        println!("LumaOS 引擎\n\"Rust\"");
    }"#,
        "{14} -4 4 true false\nLumaOS 引擎\n\"Rust\"",
    );
    success(
        r#"fn main() { let x = 1; let x = x + 1; println!("{x}") }"#,
        "2",
    );
    success("fn main() { /* { /* */ } */ // }\n}", "");
}

#[test]
fn module_resolution_and_entry() {
    let root = r#"mod math;
    fn main() {
        let answer = math::add(19, 23);
        println!("answer = {answer}");
    }"#;
    let math = "pub fn add(a: i32, b: i32) -> i32 { a + b }";
    let files = [
        ("math.rs", math),
        ("main.rs", root),
        ("draft.rs", "unfinished"),
    ];
    assert_eq!(project(&files, 1), (0, "answer = 42".to_string()));
    assert_eq!(project(&files, 0).0, 2);
    assert_eq!(program(root).0, 3);
    assert_eq!(
        project(&[("main.rs", root), ("math.rs", &math[4..])], 0).0,
        4
    );
    assert_eq!(
        project(
            &[
                ("main.rs", root),
                ("math.rs", "pub fn add(a:i32,b:i32)->i32 {\n a / 0\n}")
            ],
            0
        ),
        (9, "math.rs:2 E09 division".to_string())
    );
}

#[test]
fn calls_branches_scopes_and_loops() {
    success(
        r#"fn main() {
        let mut i = 0;
        let mut sum = 0;
        while i < 5 { let next = i + 1; sum += next; i = next; }
        println!("{} {sum} {}", fact(5), sign(-7));
    }
    fn fact(n:i32)->i32 { if n <= 1 { 1 } else { n * fact(n - 1) } }
    fn sign(x:i32)->i32 { if x < 0 { return -1; } return 1; }
    "#,
        "120 15 -1",
    );
    success(
        r#"fn main(){println!("{} {}", call(1),call(2));}
    fn call(n:i32)->i32 { println!("call {n}"); n+n }"#,
        "call 1\ncall 2\n2 4",
    );
    success(
        r#"fn main(){println!("{} {}", 2 + f(true), f(false));}
    fn f(ok:bool)->i32 { 4 + if ok { return 7; } else { 8 } }"#,
        "9 12",
    );
    assert_eq!(
        program("fn main(){ if true { let x = 1; } let y = x; }").0,
        4
    );
}

#[test]
fn ranges_and_short_circuit_evaluation() {
    success(
        r#"fn main() {
            let mut end = 5;
            let mut sum = 0;
            for n in 1..=end { sum += n; end = 0; }
            for n in 7..7 { sum += n; }
            for n in -2..2 { sum += n; }
            println!("{sum}");
            for i in 254u8..=255 { println!("{i}"); }
            let zero = 0;
            let ok = zero != 0 && 1 / zero > 0;
            println!("{} {ok}", true || 1 / zero == 0 && false);
        }"#,
        "13\n254\n255\ntrue false",
    );
    assert_eq!(program("fn main(){ for i in 1..5 { i = 9; } }").0, 5);
    assert_eq!(program("fn main(){ for i in 1..5 {} let n=i; }").0, 4);
    assert_eq!(program("fn main(){ let a = 1 || true; }").0, 5);
    assert_eq!(program("fn main(){ let a = false && 3; }").0, 5);
}

#[test]
fn integer_ranges_and_checked_arithmetic() {
    success(
        r#"fn main(){
        let a: i64 = -9223372036854775808;
        let b: u64 = 18_446_744_073_709_551_615;
        let small: i8 = -128;
        println!("{a} {b} {small}");
        println!("{} {} {}", -7 / 3, -7 % 3, 5u8 * 2);
        println!("{} {}", -23 < -12, b > 0);
    }"#,
        "-9223372036854775808 18446744073709551615 -128\n-2 -1 10\ntrue true",
    );
    for expr in [
        "256u8",
        "255u8+1",
        "0u32-1",
        "128i8",
        "-129i8",
        "-128i8 / -1",
        "-128i8 % -1",
        "-(-128i8)",
        "9223372036854775807i64+1",
        "18446744073709551616u64",
        "18446744073709551615u64 * 2",
    ] {
        assert_eq!(
            program(&format!("fn main(){{let x = {expr};}}")).0,
            8,
            "{expr}"
        );
    }
}

#[test]
fn diagnostics_do_not_leak_partial_output() {
    assert_eq!(
        program("fn main(){\n println!(\"partial\");\n let x = 123 / 0;\n}"),
        (9, "main.rs:3 E09 division".to_string())
    );
    for (src, code) in [
        ("fn main( {", 1),
        ("fn f() {}", 2),
        ("fn main(x:i32){}", 2),
        ("mod x; fn main(){}", 3),
        ("fn main(){unknown();}", 4),
        ("fn main(){let x=true+1;}", 5),
        ("fn main(){let x=1; x=2;}", 5),
        ("fn main(){let a:u8=1i32;}", 5),
        ("fn main(){f();} fn f(a:u8){}", 6),
        ("fn main(){println!(\"{}\");}", 7),
        ("fn main(){let a=1/0;}", 9),
        ("fn main(){let a = ;}", 1),
        ("fn main(){} /* unfinished", 1),
    ] {
        assert_eq!(program(src).0, code, "{src}");
    }
}

#[test]
fn compiler_capacity_and_full_arity() {
    success(
        r#"fn main() {
            let result = total(1,2,3,4,5,6,7,8);
            println!("{}{}{}{}{}{}{}{}", 1,2,3,4,5,6,7,result);
        }
        fn total(a:i32,b:i32,c:i32,d:i32,e:i32,f:i32,g:i32,h:i32)->i32 {
            a+b+c+d+e+f+g+h
        }"#,
        "123456736",
    );
    let mut src = String::from("fn main(){}");
    for i in 0..63 {
        src.push_str(&format!("fn f{i}(){{}}"));
    }
    success(&src, "");
    src.push_str("fn extra(){}");
    assert_eq!(program(&src).0, 10);
    let full = format!("pub fn f(){{{}}}", "0;".repeat(2000));
    let files = [
        ("main.rs", "mod a; mod b; fn main(){}"),
        ("a.rs", &full),
        ("b.rs", &full),
    ];
    assert_eq!(project(&files, 0), (10, "b.rs:1 E10 capacity".to_string()));
    assert_eq!(
        program(&format!("{}fn main(){{bad();}}", "\n".repeat(4000))),
        (4, "main.rs:4001 E04 name".to_string())
    );
}

#[test]
fn bounded_resources() {
    assert_eq!(program("fn main(){main();}").0, 11);
    assert_eq!(program("fn main(){while true {}}").0, 11);
    assert_eq!(program("fn main(){while true {println!();}}").0, 12);
    assert_eq!(
        program(&format!(
            "fn main(){{let a={}1{};}}",
            "(".repeat(200),
            ")".repeat(200)
        ))
        .0,
        10
    );
    assert_eq!(
        program(&format!("fn main(){{{}}}", "let a=1;".repeat(61))).0,
        10
    );
    for n in [63, 64] {
        let src = format!("fn main(){{println!(\"{}\");}}", "x".repeat(n));
        assert_eq!(program(&src).0, if n == 63 { 0 } else { 12 });
    }
    assert_eq!(program(&" ".repeat(4097)).0, 13);
    assert_eq!(project(&[], 0).0, 13);
    assert_eq!(project(&[("main.rs", "fn main(){}")], 1).0, 13);
    assert_eq!(project(&[("a.rs", ""); 9], 0).0, 13);
    assert_eq!(project(&[("a.rs", ""); 2], 0).0, 13);
}

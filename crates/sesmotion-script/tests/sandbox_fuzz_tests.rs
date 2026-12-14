//! Fuzz-style robustness tests for the `sesmotion-script` JS-subset sandbox.

use sesmotion_script::{Sandbox, SandboxLimits};

#[test]
fn sandbox_rejects_or_bounds_unsupported_js_without_panic_or_hang() {
    let adversarial = [
        "",
        "(",
        "class Foo { constructor() {} }",
        "const fn = (x) => x + 1; fn(2);",
        "async function run() { await fetch('http://example.com'); }",
        "while (true) { let x = 1; }",
        "for (let i = 0; i < 999999999; i++) {}",
        "let o = {}; o.__proto__.polluted = true;",
        "eval('1+1');",
        "new Function('return 1')();",
        "require('fs').readFileSync('/etc/passwd');",
        "process.exit(1);",
        "((((((((((((((((((((((((((((((1))))))))))))))))))))))))))))))",
        "let a = [1,2,3].map(x => x * 2);",
        "try { throw new Error('boom'); } catch (e) {}",
        "import fs from 'fs';",
    ];

    for code in adversarial {
        let mut sb = Sandbox::new(SandboxLimits::default());
        let _ = sb.eval(code);
    }

    // Deterministic token fuzzing (300 iterations) with tight op budget.
    let mut seed: u64 = 0xBEEF_1234;
    let tokens = [
        "let ",
        "const ",
        "function ",
        "return ",
        "if ",
        "else ",
        "for ",
        "while ",
        "(",
        ")",
        "{",
        "}",
        "[",
        "]",
        ";",
        "=",
        "+",
        "-",
        "*",
        "/",
        "==",
        "===",
        "1",
        "0",
        "'a'",
        "true",
        "null",
        "x",
        "y",
        "=>",
        ".",
    ];
    for _ in 0..300 {
        let mut code = String::new();
        for _ in 0..20 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let idx = (seed >> 32) as usize % tokens.len();
            code.push_str(tokens[idx]);
        }
        let mut sb = Sandbox::new(SandboxLimits::default());
        let _ = sb.eval(&code);
    }
}

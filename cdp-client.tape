# Run from the root of the repo: vhs <this file>. It breaks 1 line of client.rs and restores it.
Output ".audit/proof/cdp-client.mp4"
Set Shell "bash"
Set FontSize 22
Set Width 1700
Set Height 900
Set TypingSpeed 8ms
Set WaitTimeout 300s
Hide
Type "export PS1='$ ' CARGO_TARGET_DIR=$PWD/target && cargo test -q -p findsyoujobs-cdp --no-run && clear" Enter
Wait+Line /^\$$/
Show
Type "# 1. The client's 38 tests pass, on traffic recorded from Chrome 159" Enter
Type "cargo test -p findsyoujobs-cdp --test client 2>&1 | grep -E '^test |^running' | tail -14" Enter
Wait+Screen /test result: /
Sleep 3s
Type "clear" Enter
Wait+Line /^\$$/
Type "# 2. Break the code: a detached session no longer ends the sessions below it" Enter
Type `sed -i '' 's/ || session.above.contains(&ended)//' crates/cdp/src/client.rs && git diff -U0 | tail -2` Enter
Wait+Line /^\$$/
Type "cargo test -p findsyoujobs-cdp --test client detached_tab 2>&1 | grep -E '^test |^Error|left:|right:|panicked'" Enter
Wait+Screen /test result: /
Sleep 4s
Type "clear" Enter
Wait+Line /^\$$/
Type "# 3. Restore it, and the test passes again" Enter
Type "git checkout -q crates/cdp/src/client.rs && git status --short" Enter
Wait+Line /^\$$/
Type "cargo test -p findsyoujobs-cdp --test client detached_tab 2>&1 | grep -E '^test |^Error|left:|right:|panicked'" Enter
Wait+Screen /test result: /
Sleep 3s

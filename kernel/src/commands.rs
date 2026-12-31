// Таблица всех команд shell и диспетчер вызова.

use crate::cmd_disk;
use crate::cmd_fs;
use crate::cmd_math;
use crate::cmd_net;
use crate::cmd_sys;
use crate::cmd_text;
use crate::user;
use crate::{errln, oprintln};

pub struct CmdInfo {
    pub name: &'static str,
    pub usage: &'static str,
    pub desc: &'static str,
    pub category: &'static str,
}

macro_rules! cmd {
    ($name:expr, $usage:expr, $desc:expr, $cat:expr) => {
        CmdInfo {
            name: $name,
            usage: $usage,
            desc: $desc,
            category: $cat,
        }
    };
}

pub static COMMANDS: &[CmdInfo] = &[
    // --- files / ramfs ---
    cmd!("ls", "ls [-l] [-a] [path]...", "list directory contents", "files"),
    cmd!("cd", "cd [dir]", "change current directory", "files"),
    cmd!("pwd", "pwd", "print current directory", "files"),
    cmd!("mkdir", "mkdir [-p] <dir>...", "create directories", "files"),
    cmd!("rmdir", "rmdir <dir>...", "remove empty directories", "files"),
    cmd!("rm", "rm [-r] [-f] <path>...", "remove files or directories", "files"),
    cmd!("cp", "cp [-r] <src>... <dst>", "copy files or directories", "files"),
    cmd!("mv", "mv <src>... <dst>", "move or rename files", "files"),
    cmd!("touch", "touch <file>...", "create empty file if missing", "files"),
    cmd!("stat", "stat <path>...", "show file status", "files"),
    cmd!("tree", "tree [path]", "show directory tree", "files"),
    cmd!("find", "find [path] [-name pattern]", "find files by glob pattern", "files"),
    cmd!("du", "du [-h] [path]", "show disk usage of files", "files"),
    cmd!("df", "df", "show ramfs, heap and disk usage", "files"),
    cmd!("cat", "cat [-n] [file]...", "print files or stdin", "files"),
    cmd!("head", "head [-n N] [file]...", "print first N lines (10)", "files"),
    cmd!("tail", "tail [-n N] [file]...", "print last N lines (10)", "files"),
    cmd!("wc", "wc [-l] [-w] [-c] [file]...", "count lines, words, bytes", "files"),
    cmd!("more", "more [file]", "page through text 20 lines at a time", "files"),
    cmd!("less", "less [file]", "alias for more", "files"),
    cmd!("write", "write <file> <text>", "create/overwrite file with text", "files"),
    cmd!("append", "append <file> <text>", "append text to file", "files"),
    cmd!("file", "file <path>...", "guess file type", "files"),
    cmd!("basename", "basename <path> [suffix]", "strip directory from path", "files"),
    cmd!("dirname", "dirname <path>", "strip last component from path", "files"),
    cmd!("realpath", "realpath <path>", "resolve path to canonical form", "files"),
    cmd!("mkfile", "mkfile <file> <size>[k|m]", "create file filled with zeros", "files"),
    cmd!("cmp", "cmp <file1> <file2>", "compare two files byte by byte", "files"),
    cmd!("pushd", "pushd <dir>", "push directory on stack and cd", "files"),
    cmd!("popd", "popd", "pop directory from stack and cd", "files"),
    cmd!("dirs", "dirs", "show directory stack", "files"),
    // --- text ---
    cmd!("echo", "echo [-n] [-e] [text]...", "print text", "text"),
    cmd!("printf", "printf <format> [args]...", "formatted output (%s %d %x ...)", "text"),
    cmd!("grep", "grep [-i] [-v] [-n] [-c] [-q] <pat> [file]...", "search lines (^ $ . *)", "text"),
    cmd!("sort", "sort [-r] [-n] [-u] [file]...", "sort lines", "text"),
    cmd!("uniq", "uniq [-c] [-d] [-u] [-i] [file]", "filter adjacent duplicate lines", "text"),
    cmd!("cut", "cut [-d C] -f LIST | -c LIST [file]", "select fields or characters", "text"),
    cmd!("tr", "tr [-d] [-s] <set1> [set2]", "translate or delete characters", "text"),
    cmd!("rev", "rev [file]", "reverse characters in each line", "text"),
    cmd!("tac", "tac [file]", "reverse line order", "text"),
    cmd!("nl", "nl [file]", "number lines", "text"),
    cmd!("tee", "tee [-a] <file>", "copy stdin to file and stdout", "text"),
    cmd!("hexdump", "hexdump [-C] [-n N] [-s OFF] [file]", "hex dump", "text"),
    cmd!("od", "od [file]", "alias for hexdump", "text"),
    cmd!("xxd", "xxd [file]", "alias for hexdump", "text"),
    cmd!("base64", "base64 [-d] [file]", "base64 encode/decode", "text"),
    cmd!("md5sum", "md5sum [file]...", "MD5 checksum", "text"),
    cmd!("sha1sum", "sha1sum [file]...", "SHA-1 checksum", "text"),
    cmd!("sha256sum", "sha256sum [file]...", "SHA-256 checksum", "text"),
    cmd!("crc32", "crc32 [file]...", "CRC-32 checksum", "text"),
    cmd!("strings", "strings [-n N] [file]", "print printable strings", "text"),
    cmd!("upper", "upper [file]", "convert ASCII to uppercase", "text"),
    cmd!("lower", "lower [file]", "convert ASCII to lowercase", "text"),
    cmd!("rot13", "rot13 [file]", "ROT13 cipher", "text"),
    cmd!("fold", "fold [-w N] [file]", "wrap lines at width N", "text"),
    cmd!("sed", "sed 's/old/new/[g]' [file]", "simple substitution", "text"),
    // --- math / utilities ---
    cmd!("calc", "calc <expression>", "integer calculator (+ - * / % ** & | ^ << >>)", "math"),
    cmd!("expr", "expr <expression>", "alias for calc", "math"),
    cmd!("seq", "seq [first [step]] last", "print number sequence", "math"),
    cmd!("rand", "rand [max]", "random number in 0..max (100)", "math"),
    cmd!("yes", "yes [text] [count]", "repeat text (default 10 lines)", "math"),
    cmd!("true", "true", "return success status 0", "math"),
    cmd!("false", "false", "return failure status 1", "math"),
    cmd!("test", "test <expr>", "evaluate file/string/number test", "math"),
    cmd!("[", "[ <expr> ]", "alias for test with closing ]", "math"),
    cmd!("base", "base <value> [from] <to>", "convert between bases 2..36", "math"),
    cmd!("hex", "hex <number>", "print number in hex", "math"),
    cmd!("bin", "bin <number>", "print number in binary", "math"),
    cmd!("oct", "oct <number>", "print number in octal", "math"),
    cmd!("dec", "dec <number>", "parse number (0x/0b/0o) as decimal", "math"),
    cmd!("sleep", "sleep <ms|Ns>", "sleep using PIT timer", "math"),
    cmd!("time", "time <command> [args]...", "measure command time", "math"),
    cmd!("factor", "factor <number>", "prime factorization", "math"),
    cmd!("gcd", "gcd <a> <b>", "greatest common divisor", "math"),
    cmd!("lcm", "lcm <a> <b>", "least common multiple", "math"),
    cmd!("prime", "prime <number>", "check if number is prime", "math"),
    cmd!("primes", "primes <max>", "list primes up to max (10000)", "math"),
    cmd!("uuid", "uuid", "generate random UUID v4", "math"),
    cmd!("sum", "sum [number]...", "sum numbers from args or stdin", "math"),
    cmd!("roman", "roman <1..3999>", "convert number to Roman numerals", "math"),
    cmd!("dice", "dice [sides]", "roll a die", "math"),
    cmd!("coin", "coin", "flip a coin", "math"),
    // --- system ---
    cmd!("uptime", "uptime", "time since boot", "system"),
    cmd!("ticks", "ticks", "PIT timer ticks", "system"),
    cmd!("mem", "mem", "RAM, paging, heap, ramfs", "system"),
    cmd!("free", "free", "memory usage summary", "system"),
    cmd!("lsmem", "lsmem", "memory details", "system"),
    cmd!("ps", "ps", "list scheduler tasks and user processes", "system"),
    cmd!("kill", "kill [-SIG] <pid>", "send a signal to a user process (default SIGTERM)", "system"),
    cmd!("run", "run [-b] <program> [args]...", "run a ring 3 user program (hello, echo, counter, bad, spin, forkdemo, sigtest, execdemo)", "system"),
    cmd!("exec", "exec [-b] <program> [args]...", "alias for run", "system"),
    cmd!("wait", "wait [-n] [pid]", "wait for a child process (POSIX status, -n = WNOHANG)", "system"),
    cmd!("jobs", "jobs", "list background and stopped jobs", "system"),
    cmd!("fg", "fg [job]", "bring a job to the foreground", "system"),
    cmd!("bg", "bg [job]", "continue a stopped job in the background", "system"),
    cmd!("layout", "layout [en|ru|toggle]", "show or switch keyboard layout (Ctrl+Shift toggles)", "system"),
    cmd!("gfx", "gfx [on|off|status]", "VBE graphics desktop mode / status", "system"),
    cmd!("text", "text", "switch back to VGA text mode", "system"),
    cmd!("color", "color <fg> <bg>", "set VGA colors (0-15 or names)", "system"),
    cmd!("cpuid", "cpuid", "CPU vendor/model/features", "system"),
    cmd!("lscpu", "lscpu", "alias for cpuid", "system"),
    cmd!("date", "date", "CMOS RTC date/time (UTC)", "system"),
    cmd!("uname", "uname [-a] [-s] [-n] [-r] [-m]", "system information", "system"),
    cmd!("whoami", "whoami", "print current user", "system"),
    cmd!("hostname", "hostname [name]", "show or set hostname", "system"),
    cmd!("id", "id", "print uid/gid", "system"),
    cmd!("tty", "tty", "print console name", "system"),
    cmd!("disks", "disks", "list ATA disks and sizes", "system"),
    cmd!("mount", "mount [drive] [/disk]", "show or mount filesystems (ramfs, FAT32)", "system"),
    cmd!("sysinfo", "sysinfo", "system summary", "system"),
    cmd!("history", "history [-c]", "show or clear command history", "system"),
    cmd!("alias", "alias [name=value]...", "show or set aliases", "system"),
    cmd!("unalias", "unalias <name>... | -a", "remove aliases", "system"),
    cmd!("env", "env", "list environment variables", "system"),
    cmd!("set", "set [NAME=VALUE]...", "list or set variables", "system"),
    cmd!("export", "export [NAME=VALUE]...", "list or set variables", "system"),
    cmd!("unset", "unset <name>...", "remove variables", "system"),
    cmd!("about", "about", "kernel information", "system"),
    cmd!("help", "help [command]", "list commands or show command help", "system"),
    cmd!("man", "man <command>", "alias for help <command>", "system"),
    cmd!("which", "which <command>...", "locate a command or alias", "system"),
    cmd!("type", "type <command>...", "alias for which", "system"),
    cmd!("clear", "clear", "clear the screen", "system"),
    cmd!("version", "version", "kernel version", "system"),
    cmd!("motd", "motd", "message of the day", "system"),
    cmd!("acpi", "acpi [poweroff|reboot]", "show ACPI tables and SLP_TYP/reset info", "system"),
    cmd!("reboot", "reboot", "reboot the machine (ACPI reset)", "system"),
    cmd!("shutdown", "shutdown", "power off (ACPI port)", "system"),
    cmd!("halt", "halt", "alias for shutdown", "system"),
    cmd!("poweroff", "poweroff", "alias for shutdown", "system"),
    cmd!("beep", "beep [freq] [ms]", "PC speaker beep", "system"),
    cmd!("fault", "fault", "test CPU exception handler", "system"),
    cmd!("panic", "panic", "test kernel panic handler", "system"),
    // --- network ---
    cmd!("ifconfig", "ifconfig", "show network interface (MAC/IP/link)", "network"),
    cmd!("ip", "ip [addr|link|route]", "show network interface or routes", "network"),
    cmd!("arp", "arp [-c]", "show or clear ARP table", "network"),
    cmd!("ping", "ping [-c count] <ip>", "send ICMP echo requests", "network"),
    cmd!("netstat", "netstat", "show network statistics and ARP table", "network"),
    cmd!("dhcp", "dhcp [status]", "run DHCP client (DISCOVER/OFFER/REQUEST/ACK)", "network"),
    cmd!("dns", "dns <name> | dns server <ip>", "resolve A record via DNS", "network"),
    cmd!("nslookup", "nslookup <name>", "resolve A record via DNS", "network"),
    cmd!("tcp", "tcp <ip> <port> [text...]", "TCP client: connect, send, receive", "network"),
    cmd!("udp", "udp <ip> <port> <text...>", "UDP request/reply client", "network"),
    // --- fun ---
    cmd!("banner", "banner <text>", "big ASCII banner", "fun"),
    cmd!("cowsay", "cowsay [text]...", "cow says something", "fun"),
    cmd!("coffee", "coffee", "ASCII coffee cup", "fun"),
    cmd!("fortune", "fortune", "random quote", "fun"),
    cmd!("logo", "logo", "kOS ASCII logo", "fun"),
];

pub fn find(name: &str) -> Option<&'static CmdInfo> {
    COMMANDS.iter().find(|c| c.name == name)
}

pub fn print_help(args: &[&str]) -> i32 {
    if args.is_empty() {
        oprintln!("kOS shell commands ({}):", COMMANDS.len());
        let cats = ["files", "text", "math", "system", "network", "fun"];
        for cat in cats {
            oprintln!();
            oprintln!("[{}]", cat);
            for c in COMMANDS.iter().filter(|c| c.category == cat) {
                oprintln!("  {:<12} {}", c.name, c.desc);
            }
        }
        oprintln!();
        oprintln!("Use 'help <command>' for usage. Pipes: cmd1 | cmd2, redirect: > file, >> file, < file");
        return 0;
    }
    let mut status = 0;
    for &a in args {
        match find(a) {
            Some(c) => {
                oprintln!("{} - {}", c.name, c.desc);
                oprintln!("category: {}", c.category);
                oprintln!("usage: {}", c.usage);
            }
            None => {
                errln!("help: {}: no such command", a);
                status = 1;
            }
        }
    }
    status
}

pub fn run(name: &str, args: &[&str]) -> i32 {
    match name {
        // files
        "ls" => cmd_fs::ls(args),
        "cd" => cmd_fs::cd(args),
        "pwd" => cmd_fs::pwd(args),
        "mkdir" => cmd_fs::mkdir(args),
        "rmdir" => cmd_fs::rmdir(args),
        "rm" => cmd_fs::rm(args),
        "cp" => cmd_fs::cp(args),
        "mv" => cmd_fs::mv(args),
        "touch" => cmd_fs::touch(args),
        "stat" => cmd_fs::stat(args),
        "tree" => cmd_fs::tree(args),
        "find" => cmd_fs::find(args),
        "du" => cmd_fs::du(args),
        "df" => cmd_fs::df(args),
        "cat" => cmd_fs::cat(args),
        "head" => cmd_fs::head(args),
        "tail" => cmd_fs::tail(args),
        "wc" => cmd_fs::wc(args),
        "more" | "less" => cmd_fs::more(args),
        "write" => cmd_fs::write(args),
        "append" => cmd_fs::append(args),
        "file" => cmd_fs::file(args),
        "basename" => cmd_fs::basename(args),
        "dirname" => cmd_fs::dirname(args),
        "realpath" => cmd_fs::realpath(args),
        "mkfile" => cmd_fs::mkfile(args),
        "cmp" => cmd_fs::cmp(args),
        "pushd" => cmd_fs::pushd(args),
        "popd" => cmd_fs::popd(args),
        "dirs" => cmd_fs::dirs(args),
        // text
        "echo" => cmd_text::echo(args),
        "printf" => cmd_text::printf(args),
        "grep" => cmd_text::grep(args),
        "sort" => cmd_text::sort(args),
        "uniq" => cmd_text::uniq(args),
        "cut" => cmd_text::cut(args),
        "tr" => cmd_text::tr(args),
        "rev" => cmd_text::rev(args),
        "tac" => cmd_text::tac(args),
        "nl" => cmd_text::nl(args),
        "tee" => cmd_text::tee(args),
        "hexdump" | "od" | "xxd" => cmd_text::hexdump(args),
        "base64" => cmd_text::base64(args),
        "md5sum" => cmd_text::md5sum(args),
        "sha1sum" => cmd_text::sha1sum(args),
        "sha256sum" => cmd_text::sha256sum(args),
        "crc32" => cmd_text::crc32(args),
        "strings" => cmd_text::strings(args),
        "upper" => cmd_text::upper(args),
        "lower" => cmd_text::lower(args),
        "rot13" => cmd_text::rot13(args),
        "fold" => cmd_text::fold(args),
        "sed" => cmd_text::sed(args),
        // math
        "calc" | "expr" => cmd_math::calc_cmd(args),
        "seq" => cmd_math::seq(args),
        "rand" => cmd_math::rand(args),
        "yes" => cmd_math::yes(args),
        "true" => cmd_math::true_cmd(args),
        "false" => cmd_math::false_cmd(args),
        "test" => cmd_math::test_cmd(args),
        "[" => cmd_math::bracket_cmd(args),
        "base" => cmd_math::base(args),
        "hex" => cmd_math::hex(args),
        "bin" => cmd_math::bin(args),
        "oct" => cmd_math::oct(args),
        "dec" => cmd_math::dec(args),
        "sleep" => cmd_math::sleep(args),
        "time" => cmd_math::time_cmd(args),
        "factor" => cmd_math::factor(args),
        "gcd" => cmd_math::gcd(args),
        "lcm" => cmd_math::lcm(args),
        "prime" => cmd_math::prime(args),
        "primes" => cmd_math::primes(args),
        "uuid" => cmd_math::uuid(args),
        "sum" => cmd_math::sum(args),
        "roman" => cmd_math::roman(args),
        "dice" => cmd_math::dice(args),
        "coin" => cmd_math::coin(args),
        // system
        "uptime" => cmd_sys::uptime(args),
        "ticks" => cmd_sys::ticks(args),
        "mem" => cmd_sys::mem(args),
        "free" => cmd_sys::free(args),
        "lsmem" => cmd_sys::lsmem(args),
        "ps" => cmd_sys::ps(args),
        "kill" => cmd_sys::kill(args),
        "run" | "exec" => user::cmd_run(args),
        "wait" => user::cmd_wait(args),
        "jobs" => cmd_sys::jobs(args),
        "fg" => cmd_sys::fg(args),
        "bg" => cmd_sys::bg(args),
        "layout" => cmd_sys::layout(args),
        "gfx" | "desktop" => cmd_sys::gfx_cmd(args),
        "text" => cmd_sys::text_cmd(args),
        "color" => cmd_sys::color(args),
        "cpuid" => cmd_sys::cpuid_cmd(args),
        "lscpu" => cmd_sys::lscpu(args),
        "date" => cmd_sys::date(args),
        "uname" => cmd_sys::uname(args),
        "whoami" => cmd_sys::whoami(args),
        "hostname" => cmd_sys::hostname(args),
        "id" => cmd_sys::id(args),
        "tty" => cmd_sys::tty(args),
        "disks" => cmd_disk::disks(args),
        "mount" => cmd_disk::mount(args),
        "sysinfo" => cmd_sys::sysinfo(args),
        "history" => cmd_sys::history(args),
        "alias" => cmd_sys::alias(args),
        "unalias" => cmd_sys::unalias(args),
        "env" => cmd_sys::env(args),
        "set" => cmd_sys::set_cmd(args),
        "export" => cmd_sys::export(args),
        "unset" => cmd_sys::unset(args),
        "about" => cmd_sys::about(args),
        "help" => cmd_sys::help(args),
        "man" => cmd_sys::man(args),
        "which" => cmd_sys::which(args),
        "type" => cmd_sys::which(args),
        "clear" => cmd_sys::clear(args),
        "version" => cmd_sys::version(args),
        "motd" => cmd_sys::motd(args),
        "acpi" => cmd_sys::acpi(args),
        "reboot" => cmd_sys::reboot(args),
        "shutdown" | "halt" | "poweroff" => cmd_sys::shutdown(args),
        "beep" => cmd_sys::beep(args),
        "fault" => cmd_sys::fault(args),
        "panic" => cmd_sys::panic_cmd(args),
        // network
        "ifconfig" => cmd_net::ifconfig(args),
        "ip" => cmd_net::ip(args),
        "arp" => cmd_net::arp(args),
        "ping" => cmd_net::ping(args),
        "netstat" => cmd_net::netstat(args),
        "dhcp" => cmd_net::dhcp_cmd(args),
        "dns" | "nslookup" => cmd_net::dns_cmd(args),
        "tcp" => cmd_net::tcp_cmd(args),
        "udp" => cmd_net::udp_cmd(args),
        // fun
        "banner" => cmd_sys::banner(args),
        "cowsay" => cmd_sys::cowsay(args),
        "coffee" => cmd_sys::coffee(args),
        "fortune" => cmd_sys::fortune(args),
        "logo" => cmd_sys::logo(args),
        _ => {
            errln!("Unknown command: '{}'. Type 'help'.", name);
            127
        }
    }
}

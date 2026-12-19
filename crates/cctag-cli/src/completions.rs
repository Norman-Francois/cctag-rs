//! Zero-dependency shell completion generators for `cctag`.

use std::fmt::Write as _;

use clap::ValueEnum;

/// Supported shells for `cctag completions <SHELL>`.
#[derive(Copy, Clone, Debug, ValueEnum, PartialEq, Eq)]
pub enum CompletionShell {
    Bash,
    Zsh,
    Fish,
    Powershell,
}

const SUBCOMMANDS: &[&str] = &["detect", "generate", "init-config", "completions"];
const PRESETS: &[&str] = &[
    "default",
    "low-contrast",
    "large-markers",
    "low-memory",
    "localize-only",
];
const OUTPUT_FORMATS: &[&str] = &["text", "json", "csv", "metashape", "meshroom", "colmap"];
const MARKER_FORMATS: &[&str] = &["svg", "png", "pdf"];
const PAPER_SIZES: &[&str] = &["a4", "letter", "a3"];
const SHELLS: &[&str] = &["bash", "zsh", "fish", "powershell"];
const CROWNS: &[&str] = &["3", "4"];

const DETECT_FLAGS: &[&str] = &[
    "-i",
    "--input",
    "-n",
    "--n-crowns",
    "--preset",
    "--config",
    "--bank",
    "-j",
    "--jobs",
    "--threads",
    "--max-concurrent-images",
    "--concurrent-images",
    "--layers",
    "--recursive",
    "--from-file",
    "--format",
    "--json",
    "--csv",
    "-o",
    "--output",
    "--overlay",
    "--all",
    "--normalize-16bit",
    "--debug-dir",
    "-q",
    "--quiet",
    "--stats",
    "-h",
    "--help",
];

const GENERATE_FLAGS: &[&str] = &[
    "-n",
    "--n-crowns",
    "--ids",
    "-o",
    "--out",
    "--format",
    "--paper",
    "--radius-mm",
    "--margin-mm",
    "--size-px",
    "--margin-ratio",
    "--no-label",
    "--add-cross",
    "-h",
    "--help",
];

const INIT_CONFIG_FLAGS: &[&str] = &[
    "--preset",
    "-n",
    "--n-crowns",
    "-o",
    "--output",
    "-h",
    "--help",
];

const COMPLETIONS_FLAGS: &[&str] = &["-h", "--help"];

/// Generate a shell completion script for `shell`.
pub fn generate_completion_script(shell: CompletionShell) -> String {
    match shell {
        CompletionShell::Bash => generate_bash(),
        CompletionShell::Zsh => generate_zsh(),
        CompletionShell::Fish => generate_fish(),
        CompletionShell::Powershell => generate_powershell(),
    }
}

fn generate_bash() -> String {
    let subcommands = SUBCOMMANDS.join(" ");
    let presets = PRESETS.join(" ");
    let output_formats = OUTPUT_FORMATS.join(" ");
    let marker_formats = MARKER_FORMATS.join(" ");
    let paper_sizes = PAPER_SIZES.join(" ");
    let shells = SHELLS.join(" ");
    let crowns = CROWNS.join(" ");
    let detect_flags = DETECT_FLAGS.join(" ");
    let generate_flags = GENERATE_FLAGS.join(" ");
    let init_config_flags = INIT_CONFIG_FLAGS.join(" ");
    let completions_flags = COMPLETIONS_FLAGS.join(" ");

    format!(
        r#"# bash completion for cctag
_cctag() {{
    local cur prev cmd i
    COMPREPLY=()
    cur="${{COMP_WORDS[COMP_CWORD]}}"
    prev="${{COMP_WORDS[COMP_CWORD-1]}}"

    cmd=""
    for ((i = 1; i < COMP_CWORD; i++)); do
        case "${{COMP_WORDS[i]}}" in
            detect|generate|init-config|completions)
                cmd="${{COMP_WORDS[i]}}"
                break
                ;;
        esac
    done

    case "$prev" in
        --preset)
            COMPREPLY=( $(compgen -W "{presets}" -- "$cur") )
            return 0
            ;;
        -n|--n-crowns)
            COMPREPLY=( $(compgen -W "{crowns}" -- "$cur") )
            return 0
            ;;
        --format)
            if [[ "$cmd" == "generate" ]]; then
                COMPREPLY=( $(compgen -W "{marker_formats}" -- "$cur") )
            else
                COMPREPLY=( $(compgen -W "{output_formats}" -- "$cur") )
            fi
            return 0
            ;;
        --paper)
            COMPREPLY=( $(compgen -W "{paper_sizes}" -- "$cur") )
            return 0
            ;;
        -i|--input|--config|--bank|--from-file|-o|--output|--overlay|--out|--debug-dir)
            COMPREPLY=( $(compgen -f -- "$cur") )
            return 0
            ;;
    esac

    case "$cmd" in
        detect)
            COMPREPLY=( $(compgen -W "{detect_flags}" -- "$cur") )
            ;;
        generate)
            COMPREPLY=( $(compgen -W "{generate_flags}" -- "$cur") )
            ;;
        init-config)
            COMPREPLY=( $(compgen -W "{init_config_flags}" -- "$cur") )
            ;;
        completions)
            if [[ "$cur" == -* ]]; then
                COMPREPLY=( $(compgen -W "{completions_flags}" -- "$cur") )
            else
                COMPREPLY=( $(compgen -W "{shells}" -- "$cur") )
            fi
            ;;
        *)
            if [[ "$cur" == -* ]]; then
                COMPREPLY=( $(compgen -W "{detect_flags} -V --version" -- "$cur") )
            else
                COMPREPLY=( $(compgen -W "{subcommands}" -- "$cur") )
            fi
            ;;
    esac
}}

complete -F _cctag cctag
"#
    )
}

fn generate_zsh() -> String {
    let presets = PRESETS.join(" ");
    let output_formats = OUTPUT_FORMATS.join(" ");
    let marker_formats = MARKER_FORMATS.join(" ");
    let paper_sizes = PAPER_SIZES.join(" ");
    let shells = SHELLS.join(" ");
    let crowns = CROWNS.join(" ");

    let detect_args = format!(
        r#"        '(-i --input)'{{-i,--input}}'[Input image(s) or directory(ies)]:path:_files' \
        '(-n --n-crowns)'{{-n,--n-crowns}}'[Number of crowns (3 or 4)]:crowns:({crowns})' \
        '--preset[Built-in parameter preset]:preset:({presets})' \
        '--config[JSON file with Params overrides]:file:_files -g "*.json"' \
        '--bank[Custom marker signature bank file]:file:_files' \
        '(-j --jobs --threads)'{{-j,--jobs,--threads}}'[CPU thread count (0 = auto)]:threads:' \
        '(--max-concurrent-images --concurrent-images)'{{--max-concurrent-images,--concurrent-images}}'[Max concurrent images in batch]:count:' \
        '--layers[Number of pyramid layers]:layers:' \
        '--recursive[Recursively scan directories]' \
        '--from-file[Read image paths from file (- for stdin)]:file:_files' \
        '--format[Output format]:format:({output_formats})' \
        '--json[Write results as JSON]' \
        '--csv[Write results as CSV]' \
        '(-o --output)'{{-o,--output}}'[Write output to file]:file:_files' \
        '--overlay[Save annotated overlay PNG (file or directory)]:path:_files' \
        '--all[Include unidentified/rejected candidates]' \
        '--normalize-16bit[Linearly scale 16-bit images to 8-bit before detection]' \
        '--debug-dir[Write diagnostic summary JSON and overlay PNG]:dir:_files -/' \
        '(-q --quiet)'{{-q,--quiet}}'[Suppress progress and info messages on stderr]' \
        '--stats[Print timing and summary statistics to stderr]' \
        '(-h --help)'{{-h,--help}}'[Show help]'"#
    );

    format!(
        r#"#compdef cctag

_cctag() {{
    local -a commands
    commands=(
        'detect:Detect CCTag markers in images or directories'
        'generate:Generate printable SVG, PNG, or PDF CCTag targets'
        'init-config:Print or write a starter JSON Params configuration'
        'completions:Generate shell completions'
    )

    if (( CURRENT == 2 )); then
        if [[ "$words[2]" == -* ]]; then
            _arguments -s \
                '(-V --version)'{{-V,--version}}'[Show version]' \
{detect_args}
        else
            _describe -t commands 'cctag subcommand' commands
        fi
        return
    fi

    case "$words[2]" in
        detect)
            _arguments -s \
{detect_args}
            ;;
        generate)
            _arguments -s \
                '(-n --n-crowns)'{{-n,--n-crowns}}'[Number of crowns (3 or 4)]:crowns:({crowns})' \
                '--ids[Marker ID spec (e.g. all, 0,5,12, 0..=31)]:ids:' \
                '(-o --out)'{{-o,--out}}'[Destination directory]:dir:_files -/' \
                '--format[Output marker format]:format:({marker_formats})' \
                '--paper[Paper size for PDF sheets]:paper:({paper_sizes})' \
                '--radius-mm[Outer marker radius in mm (SVG/PDF)]:mm:' \
                '--margin-mm[White margin in mm (SVG/PDF)]:mm:' \
                '--size-px[Square image size in px (PNG)]:px:' \
                '--margin-ratio[White margin ratio (PNG)]:ratio:' \
                '--no-label[Hide #id label in SVG margins]' \
                '--add-cross[Add centered gray cross inside inner disk]' \
                '(-h --help)'{{-h,--help}}'[Show help]'
            ;;
        init-config)
            _arguments -s \
                '--preset[Built-in parameter preset]:preset:({presets})' \
                '(-n --n-crowns)'{{-n,--n-crowns}}'[Number of crowns (3 or 4)]:crowns:({crowns})' \
                '(-o --output)'{{-o,--output}}'[Write JSON config to file]:file:_files -g "*.json"' \
                '(-h --help)'{{-h,--help}}'[Show help]'
            ;;
        completions)
            _arguments \
                '1:shell:({shells})' \
                '(-h --help)'{{-h,--help}}'[Show help]'
            ;;
        *)
            _arguments -s \
                '(-V --version)'{{-V,--version}}'[Show version]' \
{detect_args}
            ;;
    esac
}}

_cctag "$@"
"#
    )
}

fn generate_fish() -> String {
    let presets = PRESETS.join(" ");
    let output_formats = OUTPUT_FORMATS.join(" ");
    let marker_formats = MARKER_FORMATS.join(" ");
    let paper_sizes = PAPER_SIZES.join(" ");
    let shells = SHELLS.join(" ");
    let crowns = CROWNS.join(" ");
    let subcommands = SUBCOMMANDS.join(" ");

    let mut out = String::new();
    let _ = writeln!(out, "# fish completion for cctag");
    let _ = writeln!(out, "set -l __cctag_subcommands {subcommands}");
    let _ = writeln!(out, "complete -c cctag -f");
    let _ = writeln!(
        out,
        "complete -c cctag -n 'not __fish_seen_subcommand_from $__cctag_subcommands' -a detect -d 'Detect CCTag markers'"
    );
    let _ = writeln!(
        out,
        "complete -c cctag -n 'not __fish_seen_subcommand_from $__cctag_subcommands' -a generate -d 'Generate printable targets'"
    );
    let _ = writeln!(
        out,
        "complete -c cctag -n 'not __fish_seen_subcommand_from $__cctag_subcommands' -a init-config -d 'Write starter Params JSON'"
    );
    let _ = writeln!(
        out,
        "complete -c cctag -n 'not __fish_seen_subcommand_from $__cctag_subcommands' -a completions -d 'Generate shell completions'"
    );

    let detect_cond = "not __fish_seen_subcommand_from generate init-config completions";
    let detect_entries = [
        "-s i -l input -rF -d 'Input image(s) or directory(ies)'".to_string(),
        format!("-s n -l n-crowns -r -a '{crowns}' -d 'Number of crowns (3 or 4)'"),
        format!("-l preset -r -a '{presets}' -d 'Built-in parameter preset'"),
        "-l config -rF -d 'JSON Params override file'".to_string(),
        "-l bank -rF -d 'Custom marker signature bank file'".to_string(),
        "-s j -l jobs -r -d 'CPU thread count (0 = auto)'".to_string(),
        "-l threads -r -d 'Alias for --jobs'".to_string(),
        "-l max-concurrent-images -r -d 'Max concurrent images in batch'".to_string(),
        "-l concurrent-images -r -d 'Alias for --max-concurrent-images'".to_string(),
        "-l layers -r -d 'Number of pyramid layers'".to_string(),
        "-l recursive -d 'Recursively scan directories'".to_string(),
        "-l from-file -rF -d 'Read image paths from file (- for stdin)'".to_string(),
        format!("-l format -r -a '{output_formats}' -d 'Output format'"),
        "-l json -d 'Write results as JSON'".to_string(),
        "-l csv -d 'Write results as CSV'".to_string(),
        "-s o -l output -rF -d 'Write output to file'".to_string(),
        "-l overlay -rF -d 'Save annotated overlay PNG'".to_string(),
        "-l all -d 'Include unidentified/rejected candidates'".to_string(),
        "-l normalize-16bit -d 'Linearly scale 16-bit images to 8-bit'".to_string(),
        "-l debug-dir -rF -d 'Write diagnostic summary JSON and overlay PNG'".to_string(),
        "-s q -l quiet -d 'Suppress progress and info messages on stderr'".to_string(),
        "-l stats -d 'Print timing and summary statistics to stderr'".to_string(),
    ];
    for entry in &detect_entries {
        let _ = writeln!(out, "complete -c cctag -n '{detect_cond}' {entry}");
    }
    let _ = writeln!(
        out,
        "complete -c cctag -n 'not __fish_seen_subcommand_from $__cctag_subcommands' -s V -l version -d 'Show version'"
    );

    let gen_entries = [
        format!("-s n -l n-crowns -r -a '{crowns}' -d 'Number of crowns (3 or 4)'"),
        "-l ids -r -d 'Marker IDs (e.g. all, 0,5,12, 0..=31)'".to_string(),
        "-s o -l out -rF -d 'Destination directory'".to_string(),
        format!("-l format -r -a '{marker_formats}' -d 'Output marker format'"),
        format!("-l paper -r -a '{paper_sizes}' -d 'Paper size for PDF sheets'"),
        "-l radius-mm -r -d 'Outer marker radius in mm (SVG/PDF)'".to_string(),
        "-l margin-mm -r -d 'White margin in mm (SVG/PDF)'".to_string(),
        "-l size-px -r -d 'Square image size in px (PNG)'".to_string(),
        "-l margin-ratio -r -d 'White margin ratio (PNG)'".to_string(),
        "-l no-label -d 'Hide #id label in SVG margins'".to_string(),
        "-l add-cross -d 'Add centered gray cross inside inner disk'".to_string(),
    ];
    for entry in &gen_entries {
        let _ = writeln!(
            out,
            "complete -c cctag -n '__fish_seen_subcommand_from generate' {entry}"
        );
    }

    let _ = writeln!(
        out,
        "complete -c cctag -n '__fish_seen_subcommand_from init-config' -l preset -r -a '{presets}' -d 'Built-in parameter preset'"
    );
    let _ = writeln!(
        out,
        "complete -c cctag -n '__fish_seen_subcommand_from init-config' -s n -l n-crowns -r -a '{crowns}' -d 'Number of crowns (3 or 4)'"
    );
    let _ = writeln!(
        out,
        "complete -c cctag -n '__fish_seen_subcommand_from init-config' -s o -l output -rF -d 'Write JSON config to file'"
    );
    let _ = writeln!(
        out,
        "complete -c cctag -n '__fish_seen_subcommand_from completions' -a '{shells}' -d 'Target shell'"
    );

    out
}

fn generate_powershell() -> String {
    let quote_list = |items: &[&str]| -> String {
        items
            .iter()
            .map(|s| format!("'{s}'"))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let subcommands = quote_list(SUBCOMMANDS);
    let presets = quote_list(PRESETS);
    let output_formats = quote_list(OUTPUT_FORMATS);
    let marker_formats = quote_list(MARKER_FORMATS);
    let paper_sizes = quote_list(PAPER_SIZES);
    let shells = quote_list(SHELLS);
    let crowns = quote_list(CROWNS);
    let detect_flags = quote_list(DETECT_FLAGS);
    let generate_flags = quote_list(GENERATE_FLAGS);
    let init_config_flags = quote_list(INIT_CONFIG_FLAGS);
    let completions_flags = quote_list(COMPLETIONS_FLAGS);

    format!(
        r#"# PowerShell completion for cctag
Register-ArgumentCompleter -Native -CommandName cctag -ScriptBlock {{
    param($wordToComplete, $commandAst, $cursorPosition)

    $elements = $commandAst.CommandElements | ForEach-Object {{ $_.Extent.Text }}
    $cmd = ''
    for ($i = 1; $i -lt $elements.Count; $i++) {{
        if ($elements[$i] -in @({subcommands})) {{
            $cmd = $elements[$i]
            break
        }}
    }}

    $prev = ''
    if ($elements.Count -ge 2) {{
        $last = $elements[$elements.Count - 1]
        if ($wordToComplete -and $elements.Count -ge 2) {{
            $prev = $elements[$elements.Count - 2]
        }} else {{
            $prev = $last
        }}
    }}

    $candidates = switch ($prev) {{
        '--preset' {{ @({presets}) }}
        '-n' {{ @({crowns}) }}
        '--n-crowns' {{ @({crowns}) }}
        '--format' {{
            if ($cmd -eq 'generate') {{ @({marker_formats}) }} else {{ @({output_formats}) }}
        }}
        '--paper' {{ @({paper_sizes}) }}
        default {{
            switch ($cmd) {{
                'detect' {{ @({detect_flags}) }}
                'generate' {{ @({generate_flags}) }}
                'init-config' {{ @({init_config_flags}) }}
                'completions' {{
                    if ($wordToComplete.StartsWith('-')) {{ @({completions_flags}) }} else {{ @({shells}) }}
                }}
                default {{
                    if ($wordToComplete.StartsWith('-')) {{
                        @({detect_flags}, '-V', '--version')
                    }} else {{
                        @({subcommands})
                    }}
                }}
            }}
        }}
    }}

    $candidates | Where-Object {{ $_ -like "$wordToComplete*" }} | ForEach-Object {{
        [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_)
    }}
}}
"#
    )
}

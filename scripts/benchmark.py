#!/usr/bin/env python3
"""Benchmark Pit and Git on identical generated files; Linux, Python 3, Rust, and Git required."""
import argparse
import datetime
import json
import os
from pathlib import Path
import platform
import random
import statistics
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


MEASUREMENT_SOURCE = r'''//! Measure one Linux child command without including this helper’s startup time.


use std::ffi::{OsString, c_int, c_long};
use std::process::{Command, Stdio};
use std::time::Instant;

/// Match the seconds and microseconds fields supplied by the Linux C API.
#[repr(C)]
#[derive(Default)]
struct Timeval {
    seconds: c_long,
    microseconds: c_long,
}

/// Match Linux resource usage: CPU times, peak memory, and the remaining C fields.
#[repr(C)]
#[derive(Default)]
struct Usage {
    user: Timeval,
    system: Timeval,
    max_rss_kib: c_long,
    other_fields: [c_long; 13],
}

unsafe extern "C" {
    fn getrusage(who: c_int, usage: *mut Usage) -> c_int;
}

/// Run one command, wait for it, and print its elapsed time, CPU time, and peak memory.
fn main() {
    assert!(
        cfg!(target_os = "linux"),
        "Memory measurements require Linux."
    );
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    assert!(!args.is_empty(), "Supply the command to measure.");
    // Start just before spawning the command; waiting for it is included in elapsed time.
    let start = Instant::now();
    let status = Command::new(&args[0])
        .args(&args[1..])
        .stdout(Stdio::null())
        .status()
        .expect("Cannot start measured command");
    let wall_ns = start.elapsed().as_nanos();
    let mut usage = Usage::default();


    // SAFETY: Usage matches the Linux C layout and points to writable initialized memory.
    // -1 selects completed children. Peak RSS is a per-process maximum, not a combined total.
    assert_eq!(unsafe { getrusage(-1, &mut usage) }, 0, "getrusage failed");
    // Emit machine-readable results for the Python runner, including command failure.
    println!(
        "{{\"wall_ns\":{},\"user_us\":{},\"system_us\":{},\"peak_rss_kib\":{},\"exit_code\":{}}}",
        wall_ns,
        usage.user.seconds * 1_000_000 + usage.user.microseconds,
        usage.system.seconds * 1_000_000 + usage.system.microseconds,
        usage.max_rss_kib,
        status.code().unwrap_or(-1)
    );
    if !status.success() {
        std::process::exit(1);
    }
}
'''

OPERATIONS = {
    'add_initial': 'Stage 20,000 files',
    'commit_initial': 'Commit 20,000 files',
    'status_clean': 'Status: clean',
    'status_modified': 'Status: 4,000 modified',
    'diff_modified': 'Diff: 4,000 modified',
    'add_modified': 'Restage directory',
    'commit_modified': 'Commit 4,000 changes',
    'switch_baseline': 'Switch to baseline',
    'switch_updated': 'Switch to updated',
}


# Use fixed test identities and remove inherited repository settings so both tools get the same setup.
def environment():
    env = {key: value for key, value in os.environ.items() if not key.startswith(('GIT_', 'PIT_AUTHOR_'))}
    env.update(GIT_CONFIG_NOSYSTEM='1', GIT_CONFIG_GLOBAL=os.devnull,
               GIT_AUTHOR_NAME='Benchmark', GIT_AUTHOR_EMAIL='bench@example.com',
               GIT_COMMITTER_NAME='Benchmark', GIT_COMMITTER_EMAIL='bench@example.com',
               PIT_AUTHOR_NAME='Benchmark', PIT_AUTHOR_EMAIL='bench@example.com', LC_ALL='C')
    return env


# Disable automatic maintenance, signing, and hooks so unrelated work does not distort the timings.
def git_command(*args):
    return ['git', '-c', 'gc.auto=0', '-c', 'maintenance.auto=false',
            '-c', 'commit.gpgsign=false', '-c', f'core.hooksPath={os.devnull}',
            '-c', 'index.version=2', *args]


# Put every hundred files in a shared folder to create a repeatable directory layout.
def filename(index):
    return f'files/group_{index // 100:03d}/file_{index:05d}.txt'


# Generate repeatable 4 KiB text with 64 lines.
# Changing revision from 0 to 1 changes one header byte without changing the file size.
def content(index, revision):

    data = bytearray(random.Random(index).randbytes(2048).hex().encode('ascii'))
    for position in range(63, 4096, 64):
        data[position] = 10
    header = f'file={index:05d} revision={revision}'.encode('ascii')
    data[:len(header)] = header
    assert len(data) == 4096
    return bytes(data)


# Run setup or validation outside the timer and raise an error if the command fails.
def capture(args, cwd, env):
    result = subprocess.run(args, cwd=cwd, env=env, capture_output=True, text=True)
    if result.returncode:
        raise RuntimeError(f'{args}: {result.stderr}')
    return result.stdout


# Build both the release binary and a small Linux measurement helper.
# Run a warmup, then repeat identical Pit and Git workflows in temporary repositories.
# Check results outside the timed commands and save raw samples plus median summaries.
def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--files', type=int, default=20_000)
    parser.add_argument('--trials', type=int, default=5)
    parser.add_argument('--workdir', type=Path, default=ROOT / 'target/pit-benchmark')
    parser.add_argument('--output', type=Path, default=ROOT / 'target/pit-benchmark/results.json')
    args = parser.parse_args()
    if platform.system() != 'Linux':
        parser.error('The measurement helper uses Linux getrusage RSS units.')
    if args.files <= 0 or args.files % 100 or args.trials < 1:
        parser.error('--files must be a positive multiple of 100; --trials must be positive.')
    args.workdir = args.workdir.resolve()
    args.workdir.mkdir(parents=True, exist_ok=True)
    env = environment()
    # Build optimized code before timing, then compile the resource-measurement helper.
    capture(['cargo', 'build', '--release', '--locked', '--offline'], ROOT, env)
    helper = args.workdir / 'measure'
    helper_source = args.workdir / 'measure.rs'
    helper_source.write_text(MEASUREMENT_SOURCE)
    capture(['rustc', '-O', '--edition=2024', str(helper_source), '-o', str(helper)], ROOT, env)
    binary = ROOT / 'target/release/Pit'
    cpu = next((line.split(':', 1)[1].strip() for line in Path('/proc/cpuinfo').read_text().splitlines()
                if line.startswith('model name')), platform.processor())
    # Record the machine, workload, and measurement rules alongside the numbers.
    report = {
        'recorded_at_utc': datetime.datetime.now(datetime.timezone.utc).isoformat(),
        'source_commit': capture(['git', 'rev-parse', 'HEAD'], ROOT, env).strip(),
        'source_diff': capture(['git', 'diff', '--', 'src', 'Cargo.toml', 'Cargo.lock'], ROOT, env),
        'environment': {'os': platform.platform(), 'cpu': cpu, 'logical_cpus': os.cpu_count(),
                        'memory_total_kib': int(next(line.split()[1] for line in Path('/proc/meminfo').read_text().splitlines() if line.startswith('MemTotal:'))),
                        'filesystem': capture(['df', '-T', str(args.workdir)], ROOT, env).strip(),
                        'rustc': capture(['rustc', '--version'], ROOT, env).strip(),
                        'git': capture(['git', '--version'], ROOT, env).strip(),
                        'python': platform.python_version()},
        'workload': {'files': args.files, 'leaf_directories': args.files // 100,
                     'bytes_per_file': 4096, 'initial_bytes': args.files * 4096,
                     'modified_files': len(range(0, args.files, 5)), 'modified_header_bytes': 1,
                     'measured_trials': args.trials, 'warmup_trials': 1},
        'method': {'clock': 'Rust Instant; includes command spawn and wait, excludes helper startup',
                   'memory': 'Linux getrusage(RUSAGE_CHILDREN).ru_maxrss, KiB; per-command peak, not aggregate machine or simultaneous subprocess memory',
                   'output': 'Command stdout redirected to /dev/null; formatting cost remains',
                   'cache': 'OS caches not flushed; files generated immediately before each run; no cold-cache claim',
                   'ordering': 'One unreported-in-summary warmup per tool, then alternating Pit/Git order per trial',
                   'git_configuration': git_command(),
                   'validation': 'Git checks staged file count, committed tree IDs, modification count, switch contents and clean tracked-file state outside timings'},
        'samples': [],
    }
    reference_trees = None
    # Trial -1 is warmup. Alternate tool order for measured trials to reduce ordering bias.
    for trial in range(-1, args.trials):
        order = ['Pit', 'Git'] if trial % 2 == 0 else ['Git', 'Pit']
        for tool in order:
            with tempfile.TemporaryDirectory(prefix=f'{tool.lower()}-{trial}-', dir=args.workdir) as directory:
                cwd = Path(directory)
                print(f"{'Warmup' if trial < 0 else f'Trial {trial + 1}/{args.trials}'} {tool}: generating {args.files:,} files", flush=True)
                # Create fresh identical files for each tool run; temporary folders are removed afterward.
                for index in range(args.files):
                    path = cwd / filename(index)
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(content(index, 0))
                command = (lambda *values: [str(binary), *values]) if tool == 'Pit' else git_command
                capture(command('start') if tool == 'Pit' else command('init', '--object-format=sha1', '-b', 'main'), cwd, env)
                validation_env = dict(env, GIT_OPTIONAL_LOCKS='0')
                if tool == 'Pit':
                    validation_env.update(GIT_DIR='.pit', GIT_WORK_TREE='.')

                # Ask Git to inspect this repository, including .pit when measuring Pit.
                def validate(*values):
                    return capture(git_command(*values), cwd, validation_env)

                # Time one operation through the helper and keep its raw measurements.
                # Reject failed commands rather than including them in the performance report.
                def measure(operation, *values):
                    result = subprocess.run([str(helper), *command(*values)], cwd=cwd, env=env,
                                            capture_output=True, text=True)
                    if result.returncode:
                        raise RuntimeError(f'{tool} {operation}: {result.stderr}')
                    sample = json.loads(result.stdout)
                    assert sample['exit_code'] == 0 and sample['peak_rss_kib'] > 0
                    sample.update(tool=tool, operation=operation, trial=trial + 1,
                                  warmup=trial < 0, argv=command(*values))
                    report['samples'].append(sample)
                    print(f"  {operation}: {sample['wall_ns'] / 1e6:.3f} ms, {sample['peak_rss_kib'] / 1024:.3f} MiB", flush=True)

                # Stage and commit the starting files, then check their count and snapshot ID.
                measure('add_initial', 'add', 'files')
                assert len(validate('ls-files', '-z', '--', 'files').split('\0')) - 1 == args.files
                measure('commit_initial', 'commit', '-m', 'baseline')
                base_tree = validate('rev-parse', 'HEAD^{tree}').strip()
                capture(command('branch', 'baseline'), cwd, env)
                measure('status_clean', 'status')
                # Change every fifth file, measure status and diff, then stage and commit the edits.
                for index in range(0, args.files, 5):
                    (cwd / filename(index)).write_bytes(content(index, 1))
                measure('status_modified', 'status')
                measure('diff_modified', 'diff')
                assert len(validate('diff', '--name-only', '--', 'files').splitlines()) == report['workload']['modified_files']
                measure('add_modified', 'add', 'files')
                assert len(validate('diff', '--cached', '--name-only', '--', 'files').splitlines()) == report['workload']['modified_files']
                measure('commit_modified', 'commit', '-m', 'modify every fifth file')
                updated_tree = validate('rev-parse', 'HEAD^{tree}').strip()
                # Both tools must save exactly the same file contents and modes in both snapshots.
                trees = [base_tree, updated_tree]
                if reference_trees is None:
                    reference_trees = trees
                assert trees == reference_trees, 'Pit/Git committed different content or modes.'
                # Switch backward and forward, checking file contents and tracked cleanliness after each switch.
                measure('switch_baseline', 'switch', 'baseline')
                assert (cwd / filename(0)).read_bytes() == content(0, 0)
                assert not validate('status', '--porcelain', '--', 'files')
                measure('switch_updated', 'switch', 'main')
                assert (cwd / filename(0)).read_bytes() == content(0, 1)
                assert not validate('status', '--porcelain', '--', 'files')
                report.setdefault('verified_trees', reference_trees)

            # Save completed runs immediately so earlier samples survive a later failure.
            args.output.parent.mkdir(parents=True, exist_ok=True)
            args.output.write_text(json.dumps(report, indent=2) + '\n')
    # Summarize measured trials only. Keep warmup samples in the report but out of the medians.
    report['summary'] = []
    for operation in OPERATIONS:
        for tool in ['Pit', 'Git']:
            samples = [sample for sample in report['samples'] if sample['tool'] == tool
                       and sample['operation'] == operation and not sample['warmup']]
            report['summary'].append({
                'operation': operation, 'tool': tool,
                'median_wall_ms': statistics.median(sample['wall_ns'] / 1e6 for sample in samples),
                'min_wall_ms': min(sample['wall_ns'] / 1e6 for sample in samples),
                'max_wall_ms': max(sample['wall_ns'] / 1e6 for sample in samples),
                'median_peak_rss_mib': statistics.median(sample['peak_rss_kib'] / 1024 for sample in samples),
                'median_cpu_ms': statistics.median((sample['user_us'] + sample['system_us']) / 1000 for sample in samples),
            })
    args.output.write_text(json.dumps(report, indent=2) + '\n')
    print(f'Completed: {args.output}', flush=True)


if __name__ == '__main__':
    main()

# Copyright 2013 The Servo Project Developers. See the COPYRIGHT
# file at the top-level directory of this distribution.
#
# Licensed under the Apache License, Version 2.0 <LICENSE-APACHE or
# http://www.apache.org/licenses/LICENSE-2.0> or the MIT license
# <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
# option. This file may not be copied, modified, or distributed
# except according to those terms.

import json
import logging
import os
import os.path as path
import shutil
import subprocess
import sys
import textwrap
from contextlib import chdir
from typing import Any, List, Optional

import tidy
import wpt
import wpt.manifestupdate
import wpt.update
from mach.decorators import (
    Command,
    CommandArgument,
    CommandProvider,
)

import servo.try_parser
from servo.command_base import BuildType, CommandBase, call
from servo.util import delete

SCRIPT_PATH = os.path.split(__file__)[0]
PROJECT_TOPLEVEL_PATH = os.path.abspath(os.path.join(SCRIPT_PATH, "..", ".."))
WEB_PLATFORM_TESTS_PATH = os.path.join("tests", "wpt", "tests")
SERVO_TESTS_PATH = os.path.join("tests", "wpt", "mozilla", "tests")

# Servo depends on several `rustfmt` options that are unstable. These are still
# supported by stable `rustfmt` if they are passed as these command-line arguments.
UNSTABLE_RUSTFMT_ARGUMENTS = [
    "--config",
    "unstable_features=true",
    "--config",
    "binop_separator=Back",
    "--config",
    "imports_granularity=Module",
    "--config",
    "group_imports=StdExternalCrate",
]

# Listing these globs manually is a work-around for very slow `taplo` invocation
# on MacOS machines. If `taplo` runs fast without the globs on MacOS, this
# can be removed.
TOML_GLOBS = [
    "*.toml",
    ".cargo/*.toml",
    "components/*/*.toml",
    "components/*/*/*.toml",
    "components/media/backends/*/*.toml",
    "components/media/*/*/*/*.toml",
    "etc/ci/scenario/*.toml",
    "support/*/*.toml",
    "python/tidy/tests/*.toml",
    "python/tidy/tests/*/*.toml",
    "tests/unit/*/*.toml",
]


def format_toml_files_with_taplo(check_only: bool = True) -> int:
    taplo = shutil.which("taplo")
    if taplo is None:
        print("Could not find `taplo`. Run `./mach bootstrap` or `cargo install taplo-cli --locked`")
        return 1

    if check_only:
        return call([taplo, "fmt", "--check", *TOML_GLOBS], env={"RUST_LOG": "error"})
    else:
        return call([taplo, "fmt", *TOML_GLOBS], env={"RUST_LOG": "error"})


def format_python_files_with_ruff(check_only: bool = True) -> int:
    ruff = shutil.which("ruff")
    if ruff is None:
        print("Could not find `ruff`. Run `./mach bootstrap`")
        return 1

    if check_only:
        return call([ruff, "format", "--check", "--quiet"])
    else:
        return call([ruff, "format", "--quiet"])


def format_with_rustfmt(check_only: bool = True) -> int:
    maybe_check_only = ["--check"] if check_only else []
    result = call(["cargo", "fmt", "--", *UNSTABLE_RUSTFMT_ARGUMENTS, *maybe_check_only])
    if result != 0:
        return result

    return call(
        [
            "cargo",
            "fmt",
            "--manifest-path",
            "support/crown/Cargo.toml",
            "--",
            *UNSTABLE_RUSTFMT_ARGUMENTS,
            *maybe_check_only,
        ]
    )


def pretty_print_json_decode_error(error: json.decoder.JSONDecodeError) -> None:
    print(f"json decode error: {error}")
    # Print section around that character that raised the json decode error.
    snippet_radius = 25
    start, stop = max(0, error.pos - snippet_radius), error.pos + snippet_radius
    snippet = error.doc[start:stop]
    print("```")
    prefix = "... " if start != 0 else ""
    suffix = " ..." if stop < len(error.doc) else ""
    print(prefix, snippet, suffix, sep="")
    # If the snippet is multiline, this won't work as expected, but it's a best effort.
    right_justification = snippet_radius + 1 + len(suffix)
    print("^ Offending character".rjust(right_justification))
    print("```")


@CommandProvider
class MachCommands(CommandBase):
    def __init__(self, context: Any) -> None:
        CommandBase.__init__(self, context)
        if not hasattr(self.context, "built_tests"):
            self.context.built_tests = False

    @Command("test-unit", description="Run unit tests", category="testing")
    @CommandArgument("--package", "-p", default=None, help="Specific package to test")
    @CommandArgument("--bench", default=False, action="store_true", help="Run in bench mode")
    @CommandArgument(
        "--nocapture", default=False, action="store_true", help="Run tests with nocapture ( show test stdout )"
    )
    @CommandArgument("--code-coverage", default=False, action="store_true", help="Run in code coverage mode")
    @CommandArgument("--llvm-cov-option", default=None, action="append", help="Additional options for llvm-cov")
    @CommandArgument("--nextest-profile", default=None, help="Specify the Nextest profile to use")
    @CommandArgument("params", nargs="...", help="Command-line arguments to be passed through to Cargo nextest")
    @CommandBase.common_command_arguments(build_configuration=True, build_type=True)
    def test_unit(
        self,
        build_type: BuildType,
        params: list[str] | None = None,
        package: str | None = None,
        bench: bool = False,
        code_coverage: bool = False,
        llvm_cov_option: Optional[List[str]] = None,
        nocapture: bool = False,
        nextest_profile: str | None = None,
        **kwargs: Any,
    ) -> int:
        self.ensure_bootstrapped()

        if package:
            packages = {package}
        else:
            packages = set()

        self_contained_tests = [
            "servo-background-hang-monitor",
            "servo-base",
            "servo-constellation",
            "servo-devtools",
            "servo-fonts",
            "servo-hyper-serde",
            "servo-layout",
            "servo-layout-api",
            "servo",
            "servo-metrics",
            "servo-media-gstreamer",
            "servo-net",
            "servo-net-traits",
            "servo-paint",
            "servo-paint-api",
            "servo-pixels",
            "servo-script-traits",
            "servo-script-bindings",
            "selectors",
            "servo-config",
            "servo-url",
            "servo-storage",
            "servo-storage-traits",
            "servo-xpath",
            "servo-deny-public-fields",
            "servo-dom-struct",
            "servo-webvtt",
            "servo-webgl",
        ]
        if not packages:
            packages = set(os.listdir(path.join(self.context.topdir, "tests", "unit"))) - set([".DS_Store"])
            packages |= set(self_contained_tests)

        in_crate_packages = []
        for crate in self_contained_tests:
            try:
                packages.remove(crate)
                in_crate_packages += [crate]
            except KeyError:
                pass

        # Return if there is nothing to do.
        if len(packages) == 0 and len(in_crate_packages) == 0:
            return 0

        args: list[str] = params or []
        use_nextest = "--doc" not in args

        if build_type.is_release():
            args += ["--release"]
        elif build_type.is_dev():
            pass  # there is no argument for debug
        else:
            cargo_profile_arg = "--cargo-profile" if use_nextest else "--profile"
            args += [cargo_profile_arg, build_type.profile]

        if use_nextest and nextest_profile is not None:
            args += ["--profile", nextest_profile]

        for crate in packages:
            args += ["-p", "%s_tests" % crate]
        for crate in in_crate_packages:
            args += ["-p", crate]

        if nocapture:
            args += ["--nocapture"]
        if "--no-run" not in args:
            args += ["--no-fail-fast"]

        env = self.build_env()

        crown_cargo_command: List[str] = ["cargo"]
        cargo_command: str
        cargo_subcommand: str | None = None
        if bench:
            cargo_command = "bench"
            if code_coverage:
                print(
                    "Error: Invalid argument combination for `./mach test-unit`. "
                    "`--bench` and `--code-coverage` are mutually exclusive."
                )
                exit(1)
        elif code_coverage:
            if not use_nextest:
                print(
                    "Error: Invalid argument combination for `./mach test-unit`. "
                    "`--doc` and `--code-coverage` are mutually exclusive."
                )
                exit(1)
            cargo_llvm_cov_options: List[str] = llvm_cov_option or []
            crown_cargo_command.extend(["llvm-cov", "nextest"])
            crown_cargo_command.extend(cargo_llvm_cov_options)
            cargo_command = "llvm-cov"
            cargo_subcommand = "nextest"
            args.extend(cargo_llvm_cov_options)
        elif use_nextest:
            crown_cargo_command.extend(["nextest", "run"])
            cargo_command = "nextest"
            cargo_subcommand = "run"
        else:
            crown_cargo_command.extend(["test"])
            cargo_command = "test"
        if not self.target.is_cross_build():
            result = call(crown_cargo_command, cwd="support/crown")
            if result != 0:
                return result
        result = self.run_cargo_build_like_command(cargo_command, args, subcommand=cargo_subcommand, env=env, **kwargs)
        assert isinstance(result, int)
        return result

    @Command("test-tidy", description="Run the source code tidiness check", category="testing")
    @CommandArgument(
        "--all",
        default=False,
        action="store_true",
        dest="all_files",
        help="Check all files, and run the WPT lint in tidy, even if unchanged",
    )
    @CommandArgument("--no-progress", default=False, action="store_true", help="Don't show progress for tidy")
    @CommandArgument(
        "--github-annotations",
        default=False,
        action="store_true",
        help="Emit tidy warnings in the Github Actions annotations format",
    )
    def test_tidy(self, all_files: bool, no_progress: bool, github_annotations: bool) -> int:
        tidy_failed = tidy.scan(not all_files, not no_progress, github_annotations)
        coauthors_failed = tidy.run_coauthors_check()

        print("\r ➤  Checking formatting of Rust files...")
        rustfmt_failed = format_with_rustfmt(check_only=True)

        print("\r ➤  Checking formatting of python files...")
        ruff_format_failed = format_python_files_with_ruff()

        print("\r ➤  Checking formatting of toml files...")
        taplo_failed = format_toml_files_with_taplo()

        format_failed = rustfmt_failed or ruff_format_failed or taplo_failed
        tidy_failed = format_failed or tidy_failed or coauthors_failed
        print()
        if tidy_failed:
            print("\r ❌ test-tidy reported errors.")
        else:
            print("\r ✅ test-tidy reported no errors.")

        if format_failed:
            print("Run `./mach fmt` to fix the formatting")

        return tidy_failed

    @Command("test-scripts", description="Run tests for all build and support scripts.", category="testing")
    @CommandArgument("--verbose", "-v", default=False, action="store_true", help="Enable verbose output")
    @CommandArgument("--very-verbose", "-vv", default=False, action="store_true", help="Enable very verbose output")
    @CommandArgument(
        "--all", "-a", default=False, action="store_true", help="Run all script tests, even the slow ones."
    )
    @CommandArgument(
        "tests", default=None, nargs="...", help="Specific WebIDL tests to run, relative to the tests directory"
    )
    def test_scripts(self, verbose: bool, very_verbose: bool, all: bool, tests: list[str]) -> int:
        if very_verbose:
            logging.getLogger().level = logging.DEBUG
        elif verbose:
            logging.getLogger().level = logging.INFO
        else:
            logging.getLogger().level = logging.WARN

        passed = True

        print("Running tidy tests...")
        passed = tidy.run_tests() and passed

        import python.servo.try_parser as try_parser

        print("Running try_parser tests...")
        passed = try_parser.run_tests() and passed

        print("Running WPT tests...")
        passed = wpt.run_tests() and passed

        print("Running devtools parser tests...")
        if shutil.which("tshark"):
            try:
                result = subprocess.run(
                    ["etc/devtools_parser.py", "--json", "--read-file", "etc/devtools_parser_test.pcap"],
                    check=True,
                    capture_output=True,
                )
                expected = open("etc/devtools_parser_test.json", "rb").read()
                actual = result.stdout
                assert actual == expected, f"Incorrect output!\nExpected: {repr(expected)}\nActual:   {repr(actual)}"
                print("OK")
            except subprocess.CalledProcessError as e:
                print(f"Process failed with exit status {e.returncode}: {e.cmd}", file=sys.stderr)
                print(f"stdout: {repr(e.stdout)}", file=sys.stderr)
                print(f"stderr: {repr(e.stderr)}", file=sys.stderr)
                raise e
        else:
            print("SKIP: Install tshark manually")

        print("Verifying integrity of WebIDL parser...")
        try:
            result = subprocess.run(
                ["components/script_bindings/third_party/WebIDL/manage.py", "verify"], check=True, capture_output=True
            )
            print("OK")
        except subprocess.CalledProcessError as e:
            print(f"Process failed with exit status {e.returncode}: {e.cmd}", file=sys.stderr)
            print(f"stdout: {repr(e.stdout)}", file=sys.stderr)
            print(f"stderr: {repr(e.stderr)}", file=sys.stderr)
            raise e

        if all or tests:
            print("Running WebIDL tests...")

            test_file_dir = path.abspath(
                path.join(PROJECT_TOPLEVEL_PATH, "components", "script_bindings", "third_party", "WebIDL", "parser")
            )
            # For the `import WebIDL` in runtests.py
            sys.path.insert(0, test_file_dir)
            run_file = path.abspath(path.join(test_file_dir, "runtests.py"))
            run_globals: dict[str, Any] = {"__file__": run_file}
            exec(compile(open(run_file).read(), run_file, "exec"), run_globals)
            passed = not run_globals["run_tests"](tests, verbose or very_verbose) and passed

        return 0 if passed else 1

    @Command(
        "update-manifest",
        description="Update the cached MANIFEST.json files",
        category="testing",
        parser=wpt.manifestupdate.create_parser,
    )
    def update_manifest(self, **kwargs: Any) -> int:
        return wpt.manifestupdate.update(**kwargs)

    @Command("fmt", description="Format Rust, Python, and TOML files", category="testing")
    def format_code(self) -> int:
        with chdir(self.context.topdir):
            result = format_python_files_with_ruff(check_only=False)
            if result != 0:
                return result

            result = format_toml_files_with_taplo(check_only=False)
            if result != 0:
                return result

            return format_with_rustfmt(check_only=False)

    @Command(
        "update-wpt", description="Update the web platform tests", category="testing", parser=wpt.update.create_parser
    )
    def update_wpt(self, **kwargs: Any) -> int:
        patch = kwargs.get("patch", False)
        if not patch and kwargs["sync"]:
            print("Are you sure you don't want a patch?")
            return 1
        return wpt.update.update_tests(**kwargs)

    @Command(
        "update-net-cookies",
        description="Update the net unit tests with cookie tests from http-state",
        category="testing",
    )
    def update_net_cookies(self) -> int:
        cache_dir = path.join(self.config["tools"]["cache-dir"], "tests")
        run_file = path.abspath(
            path.join(PROJECT_TOPLEVEL_PATH, "components", "net", "tests", "cookie_http_state_utils.py")
        )
        run_globals: dict[str, Any] = {"__file__": run_file}
        exec(compile(open(run_file).read(), run_file, "exec"), run_globals)
        return run_globals["update_test_file"](cache_dir)

    @Command(
        "update-webgl", description="Update the WebGL conformance suite tests from Khronos repo", category="testing"
    )
    @CommandArgument("--version", default="2.0.0", help="WebGL conformance suite version")
    def update_webgl(self, version: str | None = None) -> None:
        base_dir = path.abspath(path.join(PROJECT_TOPLEVEL_PATH, "tests", "wpt", "mozilla", "tests", "webgl"))
        run_file = path.join(base_dir, "tools", "import-conformance-tests.py")
        dest_folder = path.join(base_dir, "conformance-%s" % version)
        patches_dir = path.join(base_dir, "tools")
        # Clean dest folder if exists
        if os.path.exists(dest_folder):
            shutil.rmtree(dest_folder)

        run_globals: dict[str, Any] = {"__file__": run_file}
        exec(compile(open(run_file).read(), run_file, "exec"), run_globals)
        return run_globals["update_conformance"](version, dest_folder, None, patches_dir)

    @Command("update-webgpu", description="Update the WebGPU conformance test suite", category="testing")
    @CommandArgument("--repo", "-r", default="https://github.com/gpuweb/cts", help="Repo to vendor cts from")
    @CommandArgument("--checkout", "-c", default="main", help="Branch or commit of repo")
    def cts(self, repo: str = "https://github.com/gpuweb/cts", checkout: str = "main") -> int:
        tdir = path.join(self.context.topdir, "tests/wpt/webgpu/tests")
        clone_dir = path.join(tdir, "cts_clone")
        # clone
        res = call(["git", "clone", "-n", repo, "cts_clone"], cwd=tdir)
        if res != 0:
            return res
        # checkout
        res = call(["git", "checkout", checkout], cwd=clone_dir)
        if res != 0:
            return res
        # build
        res = call(["npm", "ci"], cwd=clone_dir)
        if res != 0:
            return res
        res = call(["npm", "run", "wpt"], cwd=clone_dir)
        if res != 0:
            return res
        # https://github.com/gpuweb/cts/pull/2770
        delete(path.join(clone_dir, "out-wpt", "cts-chunked2sec.https.html"))
        # we have incomplete workers implementation and webgpu does not work there
        delete(path.join(clone_dir, "out-wpt", "cts-withsomeworkers.https.html"))
        cts_html = path.join(clone_dir, "out-wpt", "cts.https.html")
        # patch
        with open(cts_html, "r") as file:
            filedata = file.read()
        # files are mounted differently
        filedata = filedata.replace("src=/webgpu/common/runtime/wpt.js", "src=../webgpu/common/runtime/wpt.js")
        # Mark all webgpu tests as long to increase their timeouts. This is needed due to wgpu's slowness.
        # TODO: replace this with more fine grained solution: https://github.com/servo/servo/issues/30999
        filedata = filedata.replace(
            "<meta charset=utf-8>", '<meta charset=utf-8>\n<meta name="timeout" content="long">'
        )
        # Write the file out again
        with open(cts_html, "w") as file:
            file.write(filedata)
        logger = path.join(clone_dir, "out-wpt", "common/internal/logging/test_case_recorder.js")
        with open(logger, "r") as file:
            filedata = file.read()
        filedata.replace("info(ex) {", "info(ex) {return;")
        with open(logger, "w") as file:
            file.write(filedata)
        # copy
        delete(path.join(tdir, "webgpu"))
        shutil.copytree(path.join(clone_dir, "out-wpt"), path.join(tdir, "webgpu"))
        # update commit
        commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=clone_dir).decode()
        with open(path.join(tdir, "checkout_commit.txt"), "w") as file:
            file.write(commit)
        # clean up
        delete(clone_dir)
        print("Updating manifest.")
        return self.context.commands.dispatch("update-manifest", self.context)

    @Command(
        "try",
        description="""
        Runs try jobs by force pushing to try branch.

        Try strings:

          Platforms (combine with modifiers, e.g. linux-unit-tests, default: linux):
            linux
            linux-arm64
            mac/macos
            mac-arm/macos-arm64
            win/windows
            lint/tidy

          Modifiers (runs on checked-release if no profile given):
            unit-tests          Run unit tests
            build-libservo      Build libservo library
            coverage            Run code coverage
            capi                Run C API build
            debugmozjs          Build with a debug SpiderMonkey
            production          Use production build profile
            release             Use release build profile
            debug               Use dev build profile
          e.g. linux-unit-tests

          Meta keywords:
            full                Run all jobs (default)
            fail-fast           Cancel remaining jobs on first failure
            coverage            Run code coverage

          Examples:
            ./mach try full
            ./mach try coverage
            ./mach try linux-unit-tests-capi-production
        """,
        category="testing",
    )
    @CommandArgument("--remote", "-r", default="origin", help="A git remote to run the try job on")
    @CommandArgument(
        "try_strings",
        default=["full"],
        nargs="...",
        help="Try strings specifying which CI jobs to run. See above for full list of options.",
    )
    def try_command(self, remote: str, try_strings: list[str]) -> int:
        if subprocess.check_output(["git", "diff", "--cached", "--name-only"]).strip():
            print("Cannot run `try` with staged and uncommited changes. ")
            print("Please either commit or stash them before running `try`.")
            return 1

        remote_url = subprocess.check_output(["git", "config", "--get", f"remote.{remote}.url"]).decode().strip()
        if "github.com" not in remote_url:
            print(f"The remote provided ({remote_url}) isn't a GitHub remote.")
            return 1

        try_string = " ".join(try_strings)
        try:
            config = servo.try_parser.Config(try_string)
        except ValueError as err:
            print(f"Failed to parse `try` config because of {err}")
            return 1
        print(f"Trying on {remote} ({remote_url}) with following configuration:")
        print()
        print(textwrap.indent(config.to_json(indent=2), prefix="  "))
        print()

        # The commit message is composed of both the last commit message and the try string.
        commit_message = subprocess.check_output(["git", "show", "-s", "--format=%s"]).decode().strip()
        commit_message = f"{commit_message} ({try_string})"

        result = call(
            [
                "git",
                "commit",
                "--no-verify",
                "--quiet",
                "--allow-empty",
                "-m",
                commit_message,
                "-m",
                f"{config.to_json()}",
            ]
        )
        if result != 0:
            return result

        # From here on out, we need to always clean up the commit we added to the branch.
        try:
            result = call(["git", "push", "--no-verify", "--quiet", remote, "--force", "HEAD:try"])
            if result != 0:
                return result

            # TODO: This is a pretty naive approach to turning a GitHub remote URL (either SSH or HTTPS)
            # into a URL to the Actions page. It might be better to create this action with the `gh`
            # tool and get the real URL.
            actions_url = remote_url.replace(".git", "/actions")
            if not actions_url.startswith("https"):
                actions_url = actions_url.replace(":", "/")
                actions_url = actions_url.replace("git@", "")
                actions_url = f"https://{actions_url}"
            print(f"Actions available at: {actions_url}")

        finally:
            # Remove the last commit which only contains the try configuration.
            result = call(["git", "reset", "--quiet", "--soft", "HEAD~1"])
            if result != 0:
                print("Could not clean up try commit. Sorry! Please try to reset to the previous commit.")
            return result

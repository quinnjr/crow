// Commit messages follow Conventional Commits (https://www.conventionalcommits.org/),
// checked in CI by the `Commit messages` workflow. Run it locally with:
//
//     npx -p @commitlint/cli@21 -p @commitlint/config-conventional@21 commitlint --from origin/develop
export default {
    extends: ["@commitlint/config-conventional"],
    rules: {
        // Bodies may quote long paths, URLs and test output.
        "body-max-line-length": [0],
        // `Signed-off-by:`, `Co-Authored-By:` and `Fixes:` trailers may be long.
        "footer-max-line-length": [0],
    },
};

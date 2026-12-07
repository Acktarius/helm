## 1. Exec

- [x] 1.1 Test and implement exec on Windows (job object) and POSIX (process group): exit code, signal forwarding, cleanup of leftover children only, argv without shell.
- [x] 1.2 Test breakaway: the session stays open with a reason.

## 2. Project rules

- [x] 2.1 Test the loader: allowed keys, rejection of absolute paths, `..`, links, unknown keys, oversized files; no effect outside roots.
- [x] 2.2 Test that project rules can lengthen retention and add `never_touch` but cannot shorten retention; report shows the rule source.

## 3. Product loop

- [x] 3.1 Through `helm-cli managed exec`, run a command that starts a long-lived child and exits; assert the child is gone, the lease records the end and exit code, and an unrelated process is untouched.
- [x] 3.2 Clone a fixture repository whose `.helm/managed.toml` tries to shorten retention and label a path outside the project; assert the file is rejected and the plan is unchanged.
- [x] 3.3 Update docs and agent hook examples.

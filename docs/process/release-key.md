# Release signing key

How the maintainer creates, installs, renews and, if needed, revokes the key that signs the kailOS pacman packages. The reasons for this model are in [ADR-0004](../decisions/0004-release-signing-key-model.md). In short:

| Key | Capability | Where it lives | Expires |
|---|---|---|---|
| Primary (ed25519) | certify only | two encrypted offline media, never in CI, never in the repository | never |
| Signing subkey (ed25519) | sign only | secret part in the GitHub environment `release` | within one year |

Users trust the **primary** key (shipped by `kailos-keyring`). CI only holds a subkey that can be revoked and expires. CI holds **one** usable subkey at a time: `tools/pkg/check-release-key.sh` refuses a secret with two, because the publication signs with the only one it finds.

The user ID is always `kailOS release signing`: no personal e-mail address. Never paste a secret, a passphrase or a key into an issue, a pull request, a commit or a log.

How a new user first learns and trusts the primary fingerprint, before the first `pacman -S kailos-keyring`, is not defined by SPEC-0003. This procedure does not cover it.

## Prerequisites
- An offline machine: a live USB booted without network, or a laptop with networking off. Work in RAM only.
- Two encrypted media (for example LUKS-formatted USB sticks) **A** and **B**, kept in two different places, and a third one, **T**, used only to carry files between the offline and the online machine and erased afterwards.
- GnuPG 2.4 or later on the offline machine, and a copy of `tools/pkg/check-release-key.sh` from this repository (copy that single file onto the offline machine, for example on **T**; the checkout itself may live on another machine).
- On the online machine: a checkout of this repository, the GitHub CLI logged in as an administrator.
- A long passphrase for the primary key, stored apart from the media (password manager or paper).

## 0. Work in a private directory in memory
Everything secret lives in one directory in RAM. Every path below is under it, so that one command removes all of it at the end (step 8). Never use your everyday `~/.gnupg`.

```bash
WORK="$(mktemp -d /dev/shm/kailos-key.XXXXXX)"   # mode 700 already
chmod 700 "$WORK"
export GNUPGHOME="$WORK/gnupg"
mkdir -m 700 "$GNUPGHOME"
CHECKER=/media/T/check-release-key.sh            # where the checker script is on this machine
```

## 1. Create the keys
The primary key can only certify. gpg asks for the passphrase through pinentry.

```bash
gpg --quick-generate-key "kailOS release signing" ed25519 cert never
FPR="$(gpg --with-colons --list-keys | awk -F: '/^fpr/ { print $10; exit }')"
echo "$FPR"
```

The signing subkey can only sign and expires in one year:

```bash
gpg --quick-add-key "$FPR" ed25519 sign 1y
gpg --list-keys "$FPR"
SUB="$(gpg --with-colons --list-keys "$FPR" | awk -F: '/^sub:/ { s = 1; next } s && /^fpr:/ { last = $10; s = 0 } END { print last }')"
echo "$SUB"
```

The listing must show `[C]` for the primary key and `[S]` with an expiry date for the subkey. `$SUB` is the fingerprint of the newest subkey.

## 2. Revocation certificate
Generate it now, while the key is healthy. gpg asks for a reason (choose `0`, no reason, or `1`) and an empty description.

```bash
gpg --output "$WORK/revoke.asc" --gen-revoke "$FPR"
gpg --show-keys "$WORK/revoke.asc"
```

`--show-keys` must print a line starting with `rvs`.

## 3. Back up the primary key
Export the full secret key (gpg asks for the passphrase), the public key and the revocation certificate:

```bash
gpg --armor --export-secret-keys "$FPR" > "$WORK/primary-secret.asc"
gpg --armor --export "$FPR" > "$WORK/kailos-public.asc"
```

Copy `primary-secret.asc`, `kailos-public.asc` and `revoke.asc` from `$WORK` to **both** encrypted media A and B.

Check that each medium is readable, in a fresh empty keyring, before you trust it (replace `/media/A` by the mount point):

```bash
CHECK="$WORK/check"
mkdir -m 700 "$CHECK"
GNUPGHOME="$CHECK" gpg --import /media/A/primary-secret.asc
GNUPGHOME="$CHECK" gpg --list-secret-keys --with-colons | awk -F: '/^fpr/ { print $10; exit }'
echo test | GNUPGHOME="$CHECK" gpg --clearsign > /dev/null
GNUPGHOME="$CHECK" gpg --show-keys /media/A/revoke.asc
GNUPGHOME="$CHECK" gpgconf --kill all
rm -rf "$CHECK"
```

The fingerprint must equal `$FPR`, the signature must succeed with your passphrase and `--show-keys` must print `rvs`. Repeat for medium B. Keep the revocation certificate away from the key it revokes if you can: anyone holding it can revoke the key.

## 4. Public files for the repository
The public key and the fingerprint are public. Write them in `$WORK` and keep them for step 7:

```bash
mkdir -m 700 "$WORK/public"
gpg --export "$FPR" > "$WORK/public/kailos.gpg"
printf '%s:4:\n' "$FPR" > "$WORK/public/kailos-trusted"
```

`kailos.gpg` must contain the **current** signing subkey: `release.yml` verifies every signature against it before publishing.

## 5. Make the copy for CI
CI gets **one** subkey, without the primary secret and without a passphrase (CI cannot type one). Work in a scratch keyring that holds a copy of the key:

```bash
SCRATCH="$WORK/scratch"
mkdir -m 700 "$SCRATCH"
gpg --export-secret-keys "$FPR" | GNUPGHOME="$SCRATCH" gpg --import
GNUPGHOME="$SCRATCH" gpg --edit-key "$FPR"
```

In the `gpg>` prompt, type `passwd`, give the current passphrase, leave the new passphrase empty and confirm that no protection is wanted, then type `save`. Then export **only the subkey that CI must use**; the `!` makes gpg export exactly that subkey and no other:

```bash
GNUPGHOME="$SCRATCH" gpg --armor --export-secret-subkeys "$SUB!" > "$WORK/release-subkey.asc"
GNUPGHOME="$SCRATCH" gpgconf --kill all
rm -rf "$SCRATCH"
```

`release-subkey.asc` holds that subkey and a stub of the primary key: the primary secret is not in it, nor is any older subkey.

## 6. Check it before uploading
Import it into a fresh keyring, exactly as CI will, and run the checker with the fingerprint:

```bash
CI="$WORK/ci"
mkdir -m 700 "$CI"
GNUPGHOME="$CI" gpg --import "$WORK/release-subkey.asc"
GNUPGHOME="$CI" "$CHECKER" --expect "$FPR"
echo test > "$WORK/probe"
GNUPGHOME="$CI" gpg --batch --pinentry-mode loopback --passphrase '' --detach-sign --output "$WORK/probe.sig" "$WORK/probe"
GNUPGHOME="$CI" gpgconf --kill all
rm -rf "$CI" "$WORK/probe" "$WORK/probe.sig"
```

The checker must print `ok` and exit 0. It refuses, with one reason per line: a primary secret that is not a stub, a primary key that can sign, a missing or expired or revoked signing subkey, more than one usable signing subkey, a subkey with other capabilities, a subkey without expiry or valid for more than 366 days, and a fingerprint other than `$FPR`. It warns when less than 30 days remain. The signature with an empty passphrase must succeed: if gpg asks for or fails on a passphrase, redo step 5.

## 7. Carry the public files and the subkey, then set up GitHub
The files travel on the encrypted medium **T**, from the offline machine to the online machine. Nothing else leaves the offline machine.

On the offline machine, copy the three files to T (mounted on `/media/T`):

```bash
cp "$WORK/public/kailos.gpg" "$WORK/public/kailos-trusted" "$WORK/release-subkey.asc" /media/T/
echo "$FPR"
```

Write the fingerprint down (or read it aloud), do not copy it from a file. On the online machine, mount T, set `REPO` to your checkout and compare the fingerprint before you trust the files:

```bash
REPO=/path/to/your/kailos/checkout
cp /media/T/kailos.gpg /media/T/kailos-trusted "$REPO/packaging/kailos-keyring/"
cat "$REPO/packaging/kailos-keyring/kailos-trusted"   # must show the fingerprint you wrote down
```

Commit both files in a pull request. Then, on the online machine, in the repository settings:

1. **Tag rules**: Settings, Rules, Rulesets. Two tag rulesets targeting tags matching `v*`, enforcement active (a single ruleset cannot do both: with creation restricted and an empty bypass list, nobody could create a release tag):
   - `release tags: immutable`: restrict updates and deletions, **bypass list empty**, so nobody can move or delete a release tag;
   - `release tags: admins create`: restrict creations, bypass list holding only the **Repository admin** role, so only maintainers can create one.
2. **Environment**: Settings, Environments, new environment named `release`.
   - Required reviewers: the maintainer. GitHub offers required reviewers (and wait timers) on a private repository only with GitHub Enterprise: while the repository is private, the environment holds only the tag restriction below, and the secret is **not** uploaded until the reviewers rule is set (the repository goes public before the first release).
   - **Uncheck "Allow administrators to bypass configured protection rules"**: otherwise an administrator, or a stolen administrator token, publishes without the approval.
   - Deployment branches and tags: selected branches and tags, add the tag pattern `v*` (and nothing else).
3. **Protection of `main`** (branch ruleset): pull request required, no force push, no deletion, no bypass. `release.yml` relies on it: the `build` job only checks that the tagged commit is an ancestor of `origin/main`, which proves something only if nobody can push anything to `main` unreviewed.
4. **Secret**: in the `release` environment (not a repository secret), add `RELEASE_SIGNING_SUBKEY` with the content of `release-subkey.asc`. With the GitHub CLI, from the medium:

```bash
gh secret set RELEASE_SIGNING_SUBKEY --env release --repo Calixteair/kailos < /media/T/release-subkey.asc
```

5. Make sure no repository-level or organisation-level secret with that name exists.

Then erase T: `shred` does not work on flash memory, so reformat the whole medium (`cryptsetup luksFormat` on the device destroys the header and with it the content) or destroy it.

A release is then: merge to `main`, set the tag `v<workspace version>` on that commit, approve the `publish` job when GitHub asks.

## 8. Clean up, and what remains
On the offline machine, remove everything that was created, in this order:

```bash
GNUPGHOME="$GNUPGHOME" gpgconf --kill all
unset GNUPGHOME
rm -rf "$WORK"      # keyring, revoke.asc, primary-secret.asc, kailos-public.asc, public/, release-subkey.asc
```

`$WORK` holds every file this procedure created on the machine, so nothing else needs removing. It is in RAM: also power the machine off. Unmount A, B and T. The copies on T are erased in step 7.

What exists at the end:

| Item | Where it lives | Who can read it |
|---|---|---|
| Primary secret key (and the subkeys, in `primary-secret.asc`) | media A and B, encrypted | whoever has a medium and the media passphrase, then the primary passphrase |
| Primary passphrase, media passphrase | password manager or paper | the maintainer |
| Revocation certificate `revoke.asc` | media A and B | whoever has a medium and its passphrase (it can revoke the key) |
| Public key `kailos.gpg`, fingerprint `kailos-trusted` | the repository, `kailos-keyring` | everyone |
| CI copy of the subkey (secret `RELEASE_SIGNING_SUBKEY`) | GitHub environment `release` | nobody can read it back; the `publish` job sees it after the maintainer approves; an administrator can replace or delete it |
| Subkey in the job | a temporary directory of the runner, removed when the step ends | the job only |
| Work directory, scratch keyrings, `release-subkey.asc` | nowhere: removed | nobody |
| Medium T | erased | nobody |

## 9. Yearly renewal
Start at least two months before the subkey expires (`check-release-key.sh` warns 30 days before, in the release logs). The old subkey must still be valid until two things have happened: a release signed by the **new** subkey is out, and the `kailos-keyring` package carrying the new subkey has reached the users (`pacman -Syu` installs it, and its scriptlet runs `pacman-key --populate`, which delivers the new subkey). If the old subkey expires before that, releases fail the checker, or users refuse packages signed by a subkey they do not know yet.

1. On the offline machine, in a new private directory (step 0), import the primary key from a backup medium (as in the backup check of step 3, keeping the keyring) and add a new subkey while the old one is still valid:

   ```bash
   gpg --quick-add-key "$FPR" ed25519 sign 1y
   SUB="$(gpg --with-colons --list-keys "$FPR" | awk -F: '/^sub:/ { s = 1; next } s && /^fpr:/ { last = $10; s = 0 } END { print last }')"
   gpg --export "$FPR" > "$WORK/public/kailos.gpg"
   ```

   `kailos.gpg` now holds both subkeys. Carry it to the repository as in step 7.
2. Commit the new `kailos.gpg` and release a new `kailos-keyring`. It is still signed by the **old** subkey, which CI still holds. Wait until users have had time to update.
3. Make the CI copy of the **new** subkey only: steps 5 and 6, exporting `"$SUB!"` (the new subkey), then replace the secret `RELEASE_SIGNING_SUBKEY` (step 7, `gh secret set`). The checker refuses a secret holding both.
4. Publish a release: it is signed by the new subkey. Let the old subkey expire, or revoke it right away: `gpg --edit-key "$FPR"`, `key 1` (the number of the old subkey in the listing), `revkey`, `save`, then export `kailos.gpg` again and ship it in the next `kailos-keyring`.
5. Update the backups on both media with the new `primary-secret.asc` and `kailos-public.asc`, check them again (step 3), then clean up (step 8).

## 10. If a key leaks
Act in this order, then tell the users.

**The signing subkey leaks** (secret exposed, CI compromised, signature you did not make):
1. Delete the secret `RELEASE_SIGNING_SUBKEY` from the `release` environment.
2. On the offline machine, revoke the subkey (`gpg --edit-key "$FPR"`, `key N`, `revkey`, `save`), add a new one if you want to keep publishing (step 9, point 1), export `kailos.gpg`.
3. Publish a new `kailos-keyring` carrying the revocation and the new subkey, and announce it with the primary fingerprint. Users who already have the old subkey must refresh their keyring from the announced fingerprint (`pacman-key --add kailos.gpg`, after checking the fingerprint), because a package signed by the new subkey is not trusted before that.
4. Look at what was published since the leak and republish clean packages under a new version.

**The primary key leaks, or both backups are lost**:
1. Delete the secret and the `release` environment.
2. If the key leaked and you still have it: import `revoke.asc` into a keyring holding the key, export the revoked public key and publish it.
3. Start again from step 1 with a new primary key. Every user must make a new trust decision for the new fingerprint: announce it through the repository README and the release notes, never through a package signed by the compromised key alone. This is the cost recorded in ADR-0004.

## 11. After an interrupted publication
If the `publish` job fails or is cancelled halfway (network, runner, approval timeout), use **Re-run failed jobs** on the workflow run, never **Re-run all jobs**.

- "Re-run failed jobs" runs `publish` again on the artifact `release-packages` of the first run: the same bytes. `publish.sh` signs again (the signatures change, the packages do not), replaces the signatures, never replaces a package that is already published, and uploads the database last. The artifact is kept 7 days: after that, set a new version instead.
- "Re-run all jobs" runs `build` again first. A second build of the same commit is not guaranteed to give the same bytes, so packages already published could differ from the new ones and `publish.sh` refuses to overwrite them; packages not published yet would come from another build than the others.

Users see no unsafe state meanwhile. The database goes up last, file after file, so `pacman` keeps using the previous database until the new one is complete. In the short moment between `kailos.db` and `kailos.db.sig`, or if a package is uploaded without its signature, `pacman` refuses the database or the package (`SigLevel = Required`) with a signature error and installs nothing; the next `pacman -Syu` after the publication ends works.

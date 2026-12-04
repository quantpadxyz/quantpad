#!/usr/bin/env bash
# Publish this repository to GitHub, in one go.
#   1. Create the organization in the browser first: https://github.com/account/organizations/new (Free plan).
#   2. Log in the GitHub CLI once: gh auth login
#   3. From the repository root: ./scripts/publish.sh [org] [repo]
set -euo pipefail
ORG="${1:-quantpadxyz}"
REPO="${2:-quantpad}"
cd "$(git rev-parse --show-toplevel)"

command -v gh >/dev/null || { echo "Install the GitHub CLI: https://cli.github.com"; exit 1; }
gh auth status >/dev/null 2>&1 || gh auth login

git remote remove origin 2>/dev/null || true
gh repo create "$ORG/$REPO" --public --source . --remote origin --push \
  --homepage "https://quantpad.xyz" \
  --description "Post-quantum launchpad on Solana: coins signed with SLH-DSA (FIPS 205) and verified on-chain; bonding curve → Raydium CPMM"
gh repo edit "$ORG/$REPO" \
  --add-topic solana,post-quantum,slh-dsa,fips-205,hash-based-signatures,launchpad,bonding-curve,raydium,token-2022,rust,typescript \
  --enable-wiki=false --enable-projects=false

# the organization's profile page (github.com/$ORG), from org-profile/ next to this repository, if present
PROFILE="$(dirname "$PWD")/org-profile"
if [ -d "$PROFILE" ] && ! gh repo view "$ORG/.github" >/dev/null 2>&1; then
  (cd "$PROFILE" && git init -q -b main && git add . && git commit -qm "Organization profile" \
    && gh repo create "$ORG/.github" --public --source . --remote origin --push --description "quantpad · quantpad.xyz · x.com/quantpadxyz")
fi

cat <<DONE

  ✓ https://github.com/$ORG/$REPO

  Two things only the web interface can do:
    · social preview:  https://github.com/$ORG/$REPO/settings  →  Social preview  →  assets/social.png
    · org avatar:      https://github.com/organizations/$ORG/settings/profile  →  assets/avatar.png
DONE

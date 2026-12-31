# Orbit research records

For each Orbit research cycle maintain a formal local notebook under
`LLM/.research/`. Before writing, ensure /.git/info/exclude (via
`git rev-parse --git-path info/exclude`) contains `/LLM/.research/`, verify
the directory is untracked and ignored, and use owner-only permissions
(0700 directory, 0600 files). Never stage, publish, package, train on, index,
or include the notebook in model retrieval or a release. Keep private raw
observations local. Do not record credentials or personal conversations.

Maintain a numbered register in README.md. Open a sequential study before
experiments with UTC date, baseline revision, architectural decision,
hypothesis, controls and acceptance criteria. Append changes, failures,
run IDs, input and weight identities, benchmark outcomes, implementation
milestones and limitations. Preserve negative results and distinguish
exploratory results from promotion. Recheck exclusion and permissions on exit.

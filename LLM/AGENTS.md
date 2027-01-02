# Ariaes research records

For each Ariaes research cycle maintain a formal local notebook under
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

## Standing milestone review

Evaluate every Ariaes milestone against all six objectives below. Open with a
frozen baseline and close with measured evidence for each objective. Mark each
as improved, unchanged, regressed or untested. Explain omissions and distinguish
an unchanged component from a verified outcome.

| Objective | Evidence to record |
| --- | --- |
| Persistent associative memory | Verify retention after restart and show how retrieving prior evidence changes reasoning or concepts compared with memory disabled. |
| Adaptive cognitive pathways | Trace autonomous creation, reinforcement, weakening and refinement of connections between specialists. Compare against fixed routing. |
| Hardware independence | Require CPU and RAM only for training and inference. Record hardware, device settings and observed execution. |
| Computational efficiency | Compare quality, artifact bytes, peak RAM, CPU time, latency and correct answers per CPU-second on matched workloads. Seek gains without proportional growth. |
| Continuous experiential learning | Show transfer to held-out problems after verified experiences, check retention and rollback, and verify unchanged foundational weights. |
| Scientific validation | Freeze independent assessments, record inputs, versions, seeds and commands, run matched ablations and comprehensive regressions, and retain negative results. |

Target **165** on an experimental human-reference scale and exceed Hermes 3B
in every assessed capability, with CPU and RAM only. Preserve the legacy
index, its original 145 threshold and all no-regression gates. Its 3,194-person
cohort cannot resolve 165. Report out-of-range scores as such. Require independent
upper-tail norms before claiming 165. Never convert benchmark percentages to IQ.

Report raw points, cohort, uncertainty, change from baseline and the current
pass gate separately. Compare each faculty, generalization, conversation, memory,
safety, latency, CPU cost, peak RAM and storage on matched inputs. Record
abstentions, response policies, answer-order sensitivity, uncertainty, reference
versions and whether each run is fresh or archived. A tie, an unmeasured area
or a higher aggregate cannot establish across-the-board superiority. A score
increase alone never authorizes promotion.

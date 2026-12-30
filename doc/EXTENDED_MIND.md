# Omnix · Extended Mind

Omnix is the Extended Mind. Omnix Core is its meta-runtime.

An Extended Mind is software that helps a person think, remember and act
through a device. The person chooses the goal, the information to draw on
and the limits on what the software may do. The host application implements
those choices. A device can be useful on its own. With permission it can
also exchange requests with other agents, contributing to a collective mind.

Consider a person asking, “What did we decide last week?” Their application
can save a meeting note, retrieve the relevant passage and ask a local model
to summarize it with a reference. Creating a follow-up task needs a tool and
the appropriate approval. Asking a colleague's agent is a separate decision
about what may leave the device. Installing a module grants no such approval.

## Four faculties, six modules

The infinity symbol at the center represents the Extended Mind as a whole.
Clockwise from the upper left, the four dotted regions represent Memory,
Knowledge, Cognition and Agency. The diagram describes capabilities rather
than dependency order or biological mechanisms.

| Faculty | Purpose | Current implementation and limits |
| --- | --- | --- |
| Cognition | Interpret and respond | [Core](../modules/core/) selects a compatible bundled runtime for a model. The model supplies reasoning ability. |
| Memory | Carry experience across sessions | [Storage](../modules/storage/) persists records, snapshots and vectors. Retention, relevance, access and forgetting are host policies. |
| Knowledge | Ground an answer in evidence | [Knowledge](../modules/knowledge/) indexes passages and retrieves sources using a matching embedding profile. Retrieval does not train the model. |
| Agency | Execute approved actions and carry work forward | [Agent](../modules/agent/) orchestrates tools. [Workflow](../modules/workflow/) checkpoints steps and supports recovery, including jobs with no model. Both are previews. |

Networking connects these faculties across devices when the user chooses.
[Nexus](../modules/nexus/) provides A2A exchanges and experimental Matter
control. Keep networking separate from the four faculties. On the website,
use descriptive terms and reserve package identifiers for developer setup.


## Design rules

- Name capabilities for the problem they solve. Document public contracts,
  target support and limitations separately from provider names.
- Substitute providers only where the contract holds. LiteRT-LM and llama.cpp
  have different model formats and build requirements. SQLite and Qdrant
  Edge solve complementary problems. Switching storage can require migration
  or rebuilding an index. Advertise only tested combinations.
- Keep independent modules useful alone. Give a separate package a stable
  responsibility, a consumer and testable behavior. The number of faculties
  does not constrain the number of crates.
- Keep the Rust implementation accessible directly, expose low-level contracts
  through C and exercise them from Dart. Explain host responsibilities in
  each integration guide. Keep the main introduction language-neutral.

## Decisions to revisit

Keep the published names. Consider a Memory API once there is a reusable,
tested policy for recall, correction, retention and deletion beyond storage.
Evaluate Agency as an umbrella while preserving independent workflow users.
Keep provider packages optional when their delivery or maintenance costs
justify a separate boundary. Record compatibility and migration plans before
changing any public contract.

The vision includes personal and shared capabilities. Distinguish previews
from released SDKs, and working primitives from long-term goals in every
example. The experience of a first-party app is one use of the platform.

## ADDED Requirements

### Requirement: A caller may tag a write so its staging artefact can be found again
`WriteOptions` SHALL carry an optional caller-supplied staging tag. A provider that stages a write SHALL incorporate the tag into the artefact it creates, so that an artefact can later be identified from the tag and destination alone.

A provider that does not stage SHALL accept the tag and ignore it.

The existing contract makes a staging artefact deliberately invisible: it is hidden from the provider's own `list` (ADR-0014) and its name is not derived from the destination. That is correct for every case except one — a process killed without unwinding, whose leftovers nothing in the system can then observe. The tag is the minimum addition that makes that one case addressable without leaking the provider's naming scheme to its callers.

#### Scenario: A tagged write behaves identically to an untagged one
- **WHEN** a write is performed with a staging tag supplied
- **THEN** the published result is byte-for-byte what an untagged write would produce, and the tag is not observable at the destination

#### Scenario: A non-staging provider accepts the tag
- **WHEN** a provider that publishes without staging receives a write carrying a tag
- **THEN** the write succeeds and the tag has no effect

### Requirement: A provider can discard an incomplete write it was told to expect
`VfsProvider` SHALL offer an operation that discards any incomplete write for a given destination and staging tag, removing whatever artefact the provider would have created for it. The default implementation SHALL do nothing, since a provider that does not stage has nothing to discard.

The operation SHALL be safe to call when no such artefact exists, and SHALL NOT disturb any artefact that does not match the given tag.

This is the hook ADR-0014 anticipated when it recorded that the operation queue "is the component that will know a write was ever in flight". Keeping the removal inside the provider is ADR-0012's argument unchanged: an engine that recognised staging names by prefix would be an engine holding a recipe that the next provider does not follow.

#### Scenario: An artefact left by an interrupted write is removed
- **WHEN** a tagged write is interrupted without unwinding, and the discard operation is later called with the same destination and tag
- **THEN** the artefact is gone and the destination's parent contains no leftover entry

#### Scenario: Discarding what is not there is not an error
- **WHEN** the discard operation is called for a destination and tag with no artefact
- **THEN** it succeeds and changes nothing

#### Scenario: A different tag's artefact is left alone
- **WHEN** two tagged writes are in flight in one directory and the discard operation is called for one of the tags
- **THEN** only that tag's artefact is removed and the other write completes normally

#### Scenario: The conformance suite covers what is observable through the trait
- **WHEN** the write conformance suite runs against every provider
- **THEN** it exercises tagged writes and the discard operation for the properties any caller can see — a tag changing nothing about the published result, discarding what is not there succeeding, discarding never touching published content, and discarding one tag leaving a concurrent write under another tag able to publish

#### Scenario: Removal itself is proven at the medium, not through the trait
- **WHEN** a provider's discard operation is made to do nothing at all
- **THEN** a test that reads the medium directly fails — because a staging artefact is invisible through the trait by obligation, so no suite parameterised over the trait can observe one surviving, and a claim about removal proven only there would be proven nowhere

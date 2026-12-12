package runtime

import (
	"encoding/json"
	"sort"
	"testing"
)

// hostCompactionKeys is the field set of `CompactionRecord` in
// crates/host-core/src/transcripts.rs, which `session.appendCompaction` takes and
// `session.get` returns. The sidecar mirrors that struct by hand (audit R5), so
// a renamed or added field has to show up here as an intentional edit instead of
// drifting into a silently ignored payload.
var hostCompactionKeys = []string{
	"createdAt",
	"details",
	"firstKeptMessageId",
	"id",
	"modelId",
	"providerId",
	"retainedTail",
	"summary",
	"throughMessageId",
	"tokensBefore",
	"usage",
}

// TestCompactionRecordContract pins the write side: every key host-core would
// persist is emitted. `usage` is the one host-only field -- only the provider
// call knows it, so the sidecar omits it rather than inventing a zero value
// (`Option<Value>` on the Rust side tolerates that).
func TestCompactionRecordContract(t *testing.T) {
	record := compactionRecord{
		ID:                 "c1",
		Summary:            "summary",
		FirstKeptMessageID: "m2",
		ThroughMessageID:   "m1",
		TokensBefore:       42,
		RetainedTail:       []json.RawMessage{},
		Details:            map[string]any{"strategy": "summary"},
		ProviderID:         "provider-1",
		ModelID:            "model-1",
		CreatedAt:          "2026-12-12T00:00:00Z",
	}
	raw, err := json.Marshal(record)
	if err != nil {
		t.Fatalf("marshal: %v", err)
	}
	var emitted map[string]json.RawMessage
	if err := json.Unmarshal(raw, &emitted); err != nil {
		t.Fatalf("unmarshal: %v", err)
	}
	got := make([]string, 0, len(emitted))
	for key := range emitted {
		got = append(got, key)
	}
	sort.Strings(got)

	want := make([]string, 0, len(hostCompactionKeys))
	for _, key := range hostCompactionKeys {
		if key == "usage" {
			continue
		}
		want = append(want, key)
	}
	if len(got) != len(want) {
		t.Fatalf("compaction payload keys = %v, want %v", got, want)
	}
	for i := range want {
		if got[i] != want[i] {
			t.Fatalf("compaction payload keys = %v, want %v", got, want)
		}
	}
}

// TestHistoryCompactionReadsAHostRecord pins the read side against a record as
// host-core stores it, including the fields the sidecar never writes.
func TestHistoryCompactionReadsAHostRecord(t *testing.T) {
	raw := []byte(`{
		"id": "c1",
		"summary": "summary",
		"firstKeptMessageId": "m2",
		"throughMessageId": "m1",
		"tokensBefore": 42,
		"usage": {"input": 10, "output": 2},
		"retainedTail": [{"role": "user", "content": "again"}],
		"details": {"strategy": "summary", "generation": 1},
		"providerId": "provider-1",
		"modelId": "model-1",
		"createdAt": "2026-12-12T00:00:00Z"
	}`)
	var record historyCompaction
	if err := json.Unmarshal(raw, &record); err != nil {
		t.Fatalf("unmarshal host record: %v", err)
	}
	if record.Summary != "summary" || record.ThroughMessageID != "m1" || record.FirstKeptMessageID != "m2" {
		t.Fatalf("record = %#v", record)
	}
	if record.TokensBefore != 42 || len(record.RetainedTail) != 1 {
		t.Fatalf("record = %#v", record)
	}
	if record.Details["strategy"] != "summary" {
		t.Fatalf("details = %#v", record.Details)
	}
}
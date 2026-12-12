package agenttool

import (
	"encoding/json"
	"sort"
	"strings"
	"testing"
)

// toolContracts pins the parameter surface the desktop's host-core tools expose.
// The CLI is the side that aligns to host-core (audit R1), so a rename or an
// added parameter must show up here as an intentional edit rather than drift.
var toolContracts = map[string][]string{
	"read":  {"limit", "offset", "path"},
	"write": {"content", "path"},
	"grep":  {"caseInsensitive", "glob", "headLimit", "include", "outputMode", "path", "pattern"},
	"find":  {"glob", "limit", "path", "pattern"},
	"bash":  {"command", "run_in_background", "timeoutMs", "timeout_ms"},
	// The desktop's skill loader is `Skill` with one `id` string; the CLI uses
	// the same name and parameter so a skill or prompt written for one surface
	// works on the other (audit A2/R2).
	"Skill": {"id"},
}

func TestToolSchemaContract(t *testing.T) {
	tools := []interface {
		Name() string
		Schema() json.RawMessage
	}{
		&ReadTool{}, &WriteTool{}, &GrepTool{}, &FindTool{}, &BashTool{}, &SkillTool{},
	}
	for _, tool := range tools {
		want, ok := toolContracts[tool.Name()]
		if !ok {
			t.Fatalf("no contract recorded for tool %q", tool.Name())
		}
		var schema struct {
			Properties map[string]json.RawMessage `json:"properties"`
		}
		if err := json.Unmarshal(tool.Schema(), &schema); err != nil {
			t.Fatalf("%s schema: %v", tool.Name(), err)
		}
		got := make([]string, 0, len(schema.Properties))
		for name := range schema.Properties {
			got = append(got, name)
		}
		sort.Strings(got)
		if len(got) != len(want) {
			t.Fatalf("%s parameters = %v, want %v", tool.Name(), got, want)
		}
		for i := range want {
			if got[i] != want[i] {
				t.Fatalf("%s parameters = %v, want %v", tool.Name(), got, want)
			}
		}
	}
}

// TestReadOffsetIsZeroBased pins the one semantic difference that is easy to
// regress: host-core's Read treats offset as a 0-based line index.
func TestReadOffsetIsZeroBased(t *testing.T) {
	var schema struct {
		Properties map[string]struct {
			Description string `json:"description"`
		} `json:"properties"`
	}
	if err := json.Unmarshal((&ReadTool{}).Schema(), &schema); err != nil {
		t.Fatalf("read schema: %v", err)
	}
	if desc := schema.Properties["offset"].Description; !strings.HasPrefix(desc, "0-based") {
		t.Fatalf("offset description must document the 0-based index, got %q", desc)
	}
}
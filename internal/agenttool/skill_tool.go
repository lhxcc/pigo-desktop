// This file implements the skill tool: load a discovered skill's markdown body
// by name. It matches the desktop's `Skill` tool, which returns the skill
// instructions as tool output instead of spawning a child agent. Skills are
// still discovered and listed in the system prompt (see FormatSkillsForPrompt);
// this tool is the explicit way to expand one.
package agenttool

import (
	"context"
	"encoding/json"
	"fmt"
	"sort"
	"strings"

	"github.com/smallnest/pigo/internal/agentcore"
)

// SkillDoc is one discovered skill as the tool needs it: identity plus the
// markdown body that becomes the tool result.
type SkillDoc struct {
	Name        string
	Description string
	Body        string
	// Path is the source file, reported next to the body so the model can read
	// referenced files relative to the skill directory.
	Path string
}

// SkillTool loads a skill body by id. The tool name and parameter mirror the
// desktop's `Skill` tool (`{"id": "..."}`), so a skill, prompt, or tool-call
// example written for one surface works on the other (audit A2/R2).
type SkillTool struct {
	Skills []SkillDoc
}

type skillToolArgs struct {
	// ID is the skill to expand, as listed in the system prompt.
	ID string `json:"id"`
}

func (t *SkillTool) Name() string { return "Skill" }

func (t *SkillTool) Description() string {
	return "Load one skill's instructions by its exact id from the Skills catalog. Use it when a task matches a skill's description, then follow the returned instructions."
}

// ExecutionMode implements AgentTool. Loading a skill is side-effect free.
func (t *SkillTool) ExecutionMode() agentcore.ToolExecutionMode {
	return agentcore.ToolExecutionParallel
}

func (t *SkillTool) Schema() json.RawMessage {
	return json.RawMessage(`{
  "type": "object",
  "properties": {
    "id": {"type": "string", "description": "Exact skill id, as listed in the system prompt."}
  },
  "required": ["id"],
  "additionalProperties": false
}`)
}

func (t *SkillTool) Execute(ctx context.Context, id string, args json.RawMessage, onUpdate agentcore.ToolUpdateFunc) (agentcore.AgentToolResult, error) {
	a, bad := decodeArgs[skillToolArgs](args, "Skill")
	if bad != nil {
		return *bad, nil
	}
	name := strings.TrimSpace(a.ID)
	if name == "" {
		return errorResult("Skill: id is required"), nil
	}
	for _, s := range t.Skills {
		if s.Name != name {
			continue
		}
		header := fmt.Sprintf("# Skill: %s\n", s.Name)
		if s.Path != "" {
			header += fmt.Sprintf("\nSource: %s\n", s.Path)
		}
		return agentcore.AgentToolResult{
			Content: agentcore.ContentList{agentcore.NewTextContent(header + "\n" + s.Body)},
			Details: map[string]any{"id": s.Name, "path": s.Path},
		}, nil
	}
	names := make([]string, 0, len(t.Skills))
	for _, s := range t.Skills {
		names = append(names, s.Name)
	}
	sort.Strings(names)
	return errorResult(fmt.Sprintf("Skill: no skill with id %q (available: %s)", name, strings.Join(names, ", "))), nil
}
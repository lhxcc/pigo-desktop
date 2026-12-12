package runtime

import (
	"strings"
	"testing"
)

const skillContractDoc = `---
name: modern-go
description: Modernize Go code by applying version-appropriate idioms.
allowed-tools: Bash(gofmt:*), Read
disable-model-invocation: true
---

# Modern Go

Body line.
`

// TestParseSkillContract pins the frontmatter fields the desktop also parses.
// Both sides read the same SKILL.md files, so a change here is a cross-end
// contract change, not a local one.
func TestParseSkillContract(t *testing.T) {
	skill, err := ParseSkill("/skills/modern-go/SKILL.md", []byte(skillContractDoc))
	if err != nil {
		t.Fatalf("ParseSkill: %v", err)
	}
	if skill.Frontmatter.Name != "modern-go" {
		t.Fatalf("name = %q", skill.Frontmatter.Name)
	}
	if skill.Frontmatter.Description == "" {
		t.Fatal("description must be parsed")
	}
	want := []string{"Bash(gofmt:*)", "Read"}
	if len(skill.Frontmatter.AllowedTools) != len(want) {
		t.Fatalf("allowed-tools = %v, want %v", skill.Frontmatter.AllowedTools, want)
	}
	for i := range want {
		if skill.Frontmatter.AllowedTools[i] != want[i] {
			t.Fatalf("allowed-tools = %v, want %v", skill.Frontmatter.AllowedTools, want)
		}
	}
	if !skill.Frontmatter.DisableModelInvocation {
		t.Fatal("disable-model-invocation must be parsed")
	}
	if !strings.Contains(skill.Body, "Body line.") || strings.Contains(skill.Body, "name: modern-go") {
		t.Fatalf("body must hold the markdown after the frontmatter, got %q", skill.Body)
	}
}

// TestParseSkillDefaultsNameFromPath keeps the file-name fallback pinned: a
// skill without a `name` field is named after its file.
func TestParseSkillDefaultsNameFromPath(t *testing.T) {
	doc := "---\ndescription: A skill without a name.\n---\n\nBody.\n"
	skill, err := ParseSkill("/skills/repo-wiki.md", []byte(doc))
	if err != nil {
		t.Fatalf("ParseSkill: %v", err)
	}
	if skill.Frontmatter.Name != "repo-wiki" {
		t.Fatalf("name = %q, want the file base name", skill.Frontmatter.Name)
	}
}
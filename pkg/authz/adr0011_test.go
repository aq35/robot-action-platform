package authz

// Architecture fitness function for ADR 0011 (docs/adr/0011-authorization-permission-based.md):
// code checks permissions, never role names. Role→permission mapping lives in
// policy, so adding or renaming a role must never require a code change.

import (
	"bufio"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"testing"
)

var roleNameCheck = regexp.MustCompile(`(?i)(\.role\s*==|\brole\s*==\s*"|==\s*"admin"|"admin"\s*==|\bhasrole\()`)

func TestADR0011_NoRoleNameChecksInCode(t *testing.T) {
	root, err := filepath.Abs("../..")
	if err != nil {
		t.Fatal(err)
	}
	var violations []string
	for _, dir := range []string{"services", "pkg"} {
		err := filepath.WalkDir(filepath.Join(root, dir), func(path string, d os.DirEntry, err error) error {
			if err != nil {
				return err
			}
			if d.IsDir() || !strings.HasSuffix(path, ".go") || strings.HasSuffix(path, "_test.go") {
				return nil
			}
			f, err := os.Open(path)
			if err != nil {
				return err
			}
			defer f.Close()
			scanner := bufio.NewScanner(f)
			for line := 1; scanner.Scan(); line++ {
				text := scanner.Text()
				if line == 1 && strings.HasPrefix(text, "// Code generated") {
					return nil
				}
				if roleNameCheck.MatchString(text) {
					rel, _ := filepath.Rel(root, path)
					violations = append(violations, rel+":"+strconv.Itoa(line)+": "+strings.TrimSpace(text))
				}
			}
			return scanner.Err()
		})
		if err != nil {
			t.Fatal(err)
		}
	}
	if len(violations) > 0 {
		t.Errorf("ADR 0011: check a permission with authz.Can / RequirePermission instead of comparing role names:\n%s",
			strings.Join(violations, "\n"))
	}
}

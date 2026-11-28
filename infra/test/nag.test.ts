/**
 * Policy as code with a ratchet: cdk-nag (AWS Solutions rules) runs over the
 * whole app. Existing findings are recorded in nag-baseline.json; the test
 * fails when a NEW finding appears, and also when a recorded one disappears
 * (so the baseline only ever shrinks — remove the fixed lines).
 *
 * Accept intentional changes with:  UPDATE_NAG_BASELINE=1 npm test
 */
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import * as cdk from 'aws-cdk-lib';
import { AwsSolutionsChecks } from 'cdk-nag';
import { buildApp } from '../lib/app';

const BASELINE = path.join(__dirname, 'nag-baseline.json');

interface Report {
  pluginReports: { violations: { ruleName: string; violatingConstructs: { constructPath: string }[] }[] }[];
}

function currentFindings(): string[] {
  const outdir = fs.mkdtempSync(path.join(os.tmpdir(), 'nag-'));
  try {
    const app = new cdk.App({ outdir });
    buildApp(app);
    cdk.Validations.of(app).addPlugins(new AwsSolutionsChecks(app));
    try {
      app.synth();
    } catch {
      // Validation failures throw after writing the report; the report is what we compare.
    }
    const reportPath = path.join(outdir, 'validation-report.json');
    if (!fs.existsSync(reportPath)) return [];
    const report: Report = JSON.parse(fs.readFileSync(reportPath, 'utf8'));
    const findings = report.pluginReports.flatMap((plugin) =>
      plugin.violations.flatMap((v) => v.violatingConstructs.map((c) => `${v.ruleName} @ ${c.constructPath}`)),
    );
    return [...new Set(findings)].sort();
  } finally {
    fs.rmSync(outdir, { recursive: true, force: true });
  }
}

test('cdk-nag: 記録済みの違反から増やさない（減ったら基準も減らす）', () => {
  const findings = currentFindings();

  if (process.env.UPDATE_NAG_BASELINE) {
    fs.writeFileSync(BASELINE, JSON.stringify(findings, null, 2) + '\n');
  }
  const baseline: string[] = JSON.parse(fs.readFileSync(BASELINE, 'utf8'));

  const added = findings.filter((f) => !baseline.includes(f));
  const fixed = baseline.filter((f) => !findings.includes(f));
  // added: 新しい違反。直すか、理由を説明して UPDATE_NAG_BASELINE=1 で記録する。
  // fixed: 解消した違反。nag-baseline.json から消す（UPDATE_NAG_BASELINE=1 でもよい）。
  expect({ added, fixed }).toEqual({ added: [], fixed: [] });
});

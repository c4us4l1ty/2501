const sourceNode = document.querySelector('#source');
const runButton = document.querySelector('#run-button');
const runStatus = document.querySelector('#run-status');
const sourceState = document.querySelector('#source-state');
const resultBadge = document.querySelector('#result-badge');
const resultsEmpty = document.querySelector('#results-empty');
const resultsContent = document.querySelector('#results-content');
const candidateList = document.querySelector('#candidate-list');
const evidenceContent = document.querySelector('#evidence-content');
const evidenceState = document.querySelector('#evidence-state');

const number = (value, digits = 3) => {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—';
  return value.toExponential(digits);
};

function showError(message) {
  runStatus.textContent = message;
  runStatus.classList.add('error');
  resultBadge.textContent = 'RUN FAILED';
  resultBadge.className = 'status-badge fail';
}

function renderReport(report) {
  const cases = report.cases ?? [report];
  const rows = cases.flatMap((caseReport) => (caseReport.candidates ?? []).map((row) => ({
    ...row,
    caseName: caseReport.design ?? report.design ?? 'case',
  })));
  const admissible = rows.filter((row) => row.admissible).length;
  const outcome = report.outcome ?? (admissible === rows.length ? 'all_admissible' : 'partial');
  resultBadge.textContent = outcome === 'all_admissible'
    ? `${admissible}/${rows.length} ADMISSIBLE`
    : outcome.split('_').join(' ').toUpperCase();
  resultBadge.className = `status-badge ${outcome === 'all_admissible' ? 'pass' : 'fail'}`;
  resultsEmpty.classList.add('hidden');
  resultsContent.classList.remove('hidden');
  candidateList.replaceChildren();

  for (const issue of cases.filter((caseReport) => caseReport.diagnostic)) {
    const card = document.createElement('article');
    card.className = 'candidate-card rejected failed';
    card.innerHTML = '<div class="candidate-top"><span class="candidate-name"></span><span class="candidate-status"></span></div>';
    card.querySelector('.candidate-name').textContent = issue.input_file;
    card.querySelector('.candidate-status').textContent = issue.outcome.split('_').join(' ').toUpperCase();
    const diagnostic = document.createElement('p');
    diagnostic.className = 'rejection-reasons';
    diagnostic.textContent = issue.diagnostic;
    card.append(diagnostic);
    candidateList.append(card);
  }

  for (const row of rows) {
    const card = document.createElement('article');
    card.className = `candidate-card ${row.admissible ? '' : 'rejected'} ${row.status === 'failed' ? 'failed' : ''}`;
    const metrics = [
      ['Energy drift · rel', number(row.energy_drift_relative)],
      ['Angular momentum · rel', number(row.angular_momentum_drift_relative)],
      ['Return error · km', number(row.position_return_error_km)],
      ['Solver delta · km', number(row.solver_disagreement_km)],
      ['Newton iterations', row.newton_iterations ?? '—'],
      ['DOPRI accept / reject', row.accepted_steps === null ? '—' : `${row.accepted_steps} / ${row.rejected_steps}`],
    ];
    card.innerHTML = `<div class="candidate-top"><span class="candidate-name"></span><span class="candidate-status"></span></div><div class="metric-grid"></div>`;
    card.querySelector('.candidate-name').textContent = `${row.caseName} · ${row.name}`;
    card.querySelector('.candidate-status').textContent = row.admissible
      ? 'MEETS CONSTRAINTS'
      : row.status === 'failed' ? 'SOLVER FAILED' : 'REJECTED';
    const grid = card.querySelector('.metric-grid');
    for (const [label, value] of metrics) {
      const cell = document.createElement('div');
      const labelNode = document.createElement('div');
      const valueNode = document.createElement('div');
      labelNode.className = 'metric-label';
      labelNode.textContent = label;
      valueNode.className = 'metric-value';
      valueNode.textContent = String(value);
      cell.append(labelNode, valueNode);
      grid.append(cell);
    }
    if (row.rejection_reasons?.length) {
      const reasons = document.createElement('p');
      reasons.className = 'rejection-reasons';
      reasons.textContent = row.rejection_reasons.join('; ');
      card.append(reasons);
    }
    candidateList.append(card);
  }

  const firstCase = cases.find((item) => item.input) ?? null;
  const allFingerprints = cases.map((item) => item.source_fingerprint_fnv1a64).filter(Boolean);
  const requirements = firstCase?.requirements ?? {};
  evidenceContent.classList.remove('empty-evidence');
  evidenceContent.innerHTML = '';
  const evidence = [
    ['Aggregate outcome', report.outcome],
    ['Case outcomes', cases.map((item) => `${item.design ?? item.input_file}: ${item.outcome}`).join('; ')],
    ['Case count', String(cases.length)],
    ['Source fingerprints', allFingerprints.join(', ') || '—'],
    ['Kernel revision', report.reference?.revision],
    ['First evaluated case', firstCase ? `${firstCase.input?.semi_major_axis_km} km · e=${firstCase.input?.eccentricity} · ${firstCase.input?.elapsed_s} s` : 'No case evaluated'],
    ['Position bound', requirements.position_return_error_km === undefined ? '—' : `${requirements.position_return_error_km} km`],
    ['Model', firstCase ? `${firstCase.law} / ${firstCase.body}` : '—'],
    ['Cost interpretation', 'Counters only; no timing'],
  ];
  for (const [label, value] of evidence) {
    const labelNode = document.createElement('span');
    const valueNode = document.createElement('code');
    labelNode.textContent = label;
    valueNode.textContent = value ?? '—';
    evidenceContent.append(labelNode, valueNode);
  }
  evidenceState.textContent = 'RECORDED';
  evidenceState.classList.add('ready');
  runStatus.textContent = `Evaluation complete · ${rows.length} candidates · no wall-clock ranking`;
  runStatus.classList.remove('error');
}

async function loadExample() {
  const response = await fetch('/api/example');
  if (!response.ok) throw new Error(`Could not load example (${response.status})`);
  sourceNode.value = await response.text();
  sourceState.textContent = 'PINNED EXAMPLE';
}

async function runDesign(isInitial = false) {
  runButton.disabled = true;
  runButton.querySelector('span:first-child').textContent = 'Evaluating…';
  runStatus.textContent = 'Parsing declaration and running pinned solver adapters…';
  runStatus.classList.remove('error');
  resultBadge.textContent = 'RUNNING';
  resultBadge.className = 'status-badge pending';
  resultsContent.classList.add('hidden');
  resultsEmpty.classList.remove('hidden');
  evidenceContent.innerHTML = '<span>Source fingerprint</span><code>—</code><span>Kernel revision</span><code>—</code><span>Declared constraints</span><code>—</code>';
  evidenceContent.classList.add('empty-evidence');
  evidenceState.textContent = 'NOT GENERATED';
  evidenceState.classList.remove('ready');
  sourceState.textContent = isInitial ? 'PINNED EXAMPLE' : 'LOCAL EDIT';

  try {
    const response = await fetch('/api/run', {
      method: 'POST',
      headers: { 'Content-Type': 'text/plain; charset=utf-8' },
      body: sourceNode.value,
    });
    const payload = await response.json();
    if (!response.ok && !payload.report) throw new Error(payload.error ?? `Run failed (${response.status})`);
    if (!payload.report) throw new Error(payload.error ?? 'Evaluator returned no evidence report');
    renderReport(payload.report);
    if (!response.ok) showError(payload.error ?? 'One or more candidates were rejected');
  } catch (error) {
    showError(error.message || 'Evaluator could not run');
  } finally {
    runButton.disabled = false;
    runButton.querySelector('span:first-child').textContent = 'Evaluate candidates';
  }
}

sourceNode.addEventListener('input', () => {
  sourceState.textContent = 'UNSAVED EDIT';
});
runButton.addEventListener('click', () => runDesign(false));

loadExample()
  .then(() => runDesign(true))
  .catch((error) => showError(error.message));

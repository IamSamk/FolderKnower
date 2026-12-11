// Git mode panel: the remote address, the branch's commits (tags and stable versions
// marked), what a picked commit changed, and cherry-pick. Reads Git only; the one write
// is a cherry-pick, which waits for the confirm button and lands on a new branch.

import {
  Activity,
  ChevronLeft,
  ChevronRight,
  GitBranch,
  GitCommitHorizontal,
  Link2,
  Pause,
  ShieldCheck,
  Tag,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  type Branch,
  canTravel,
  changeList,
  commitUrl,
  type GitInfo,
  gitBranch,
  gitCancel,
  gitCompare,
  gitInfo,
  gitPickApply,
  gitPickPreview,
  gitSetRemote,
  onGitProgress,
  type Picked,
  step,
  tally,
  validRemote,
  wasCancelled,
} from "../../lib/gitmode";
import { type Commit, diffSummary, type Score, scoreAt, toScore } from "../../lib/history";
import { useStore } from "../../store";
import "./git.css";
import { Legend } from "./GitBar";
import { GitProgress } from "./GitProgress";

const short = (sha: string) => sha.slice(0, 7);
const day = (iso: string) => iso.slice(0, 10);
const SIGN = { added: "+", removed: "-", changed: "~" } as const;

/** Run Git work behind the progress bar (percent from the backend, Cancel stops it). */
async function withProgress<T>(label: string, run: () => Promise<T>): Promise<T> {
  const { setGitBusy } = useStore.getState();
  const cancel = () => void gitCancel();
  setGitBusy({ label, pct: 0, cancel });
  let off = () => {};
  try {
    off = await onGitProgress((pct) => setGitBusy({ label, pct, cancel }));
    return await run();
  } finally {
    off();
    setGitBusy(null);
  }
}

function Remote({ root, info, onSaved }: { root: string; info: GitInfo; onSaved: () => void }) {
  const [url, setUrl] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [editing, setEditing] = useState(false);
  const ok = validRemote(url);
  const save = async () => {
    setErr(null);
    try {
      await gitSetRemote(root, url.trim());
      setEditing(false);
      setUrl("");
      onSaved();
    } catch (e) {
      setErr(String(e));
    }
  };
  return (
    <section>
      <h3>Remote</h3>
      {info.remote && !editing ? (
        <div className="flex items-center gap-2">
          <Link2 size={14} strokeWidth={2.4} />
          <span className="ak-mono min-w-0 flex-1 truncate text-[12px]" title={info.remote}>
            {info.remote}
          </span>
          <button type="button" className="ak-btn" onClick={() => setEditing(true)}>
            Change
          </button>
        </div>
      ) : (
        <>
          <p className="ak-muted mb-2 text-[12px]">
            {info.remote
              ? "Type the new address. It is only saved, never contacted."
              : "No remote found in .git. Type the address to link commits to their page. It is only saved, never contacted."}
          </p>
          <input
            className="ak-git-input"
            placeholder="https://github.com/owner/repo"
            value={url}
            aria-label="Remote address"
            onChange={(e) => setUrl(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && ok && void save()}
          />
          <div className="ak-git-actions">
            <button type="button" className="ak-btn" disabled={!ok} onClick={() => void save()}>
              Save address
            </button>
            {editing && (
              <button type="button" className="ak-btn" onClick={() => setEditing(false)}>
                Cancel
              </button>
            )}
          </div>
          {err && <div className="ak-ask-err mt-2">{err}</div>}
        </>
      )}
    </section>
  );
}

function PickCard({
  root,
  commit,
  current,
  onDone,
  onCancel,
}: {
  root: string;
  commit: Commit;
  current: string;
  onDone: (p: Picked) => void;
  onCancel: () => void;
}) {
  const [summary, setSummary] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    withProgress("Checking what it changes", () => gitPickPreview(root, commit.sha)).then(
      (c) => setSummary(diffSummary(c.diff)),
      (e) => setErr(wasCancelled(e) ? "Cancelled." : String(e)),
    );
  }, [root, commit.sha]);
  const confirm = async () => {
    setBusy(true);
    setErr(null);
    try {
      onDone(await gitPickApply(root, commit.sha, true));
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="ak-git-confirm" role="alertdialog" aria-label="Confirm cherry-pick">
      <b>Pick {short(commit.sha)}?</b> {commit.subject}
      <div className="mt-1">
        {summary ? `It changes: ${summary}.` : err ? "" : "Checking what it changes…"}
      </div>
      <div className="ak-muted mt-1">
        It makes a new branch from {current} with this commit on top. Your open files and your
        branch stay as they are.
      </div>
      {err && <div className="ak-ask-err mt-1">{err}</div>}
      <div className="ak-git-actions">
        <button
          type="button"
          className="ak-btn"
          disabled={busy || !summary}
          onClick={() => void confirm()}
        >
          {busy ? "Picking…" : "Yes, pick it"}
        </button>
        <button type="button" className="ak-btn" onClick={onCancel}>
          Cancel
        </button>
      </div>
    </div>
  );
}

export function GitPanel() {
  const root = useStore((s) => s.root);
  const compare = useStore((s) => s.compare);
  const showCompare = useStore((s) => s.showCompare);
  const branchName = useStore((s) => s.gitBranch);
  const setBranch = useStore((s) => s.setGitBranch);
  const [info, setInfo] = useState<GitInfo | null>(null);
  const [data, setData] = useState<Branch | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [base, setBase] = useState<Commit | null>(null);
  const [pick, setPick] = useState<Commit | null>(null);
  const [picked, setPicked] = useState<Picked | null>(null);
  const [extra, setExtra] = useState<Map<string, Score>>(new Map());
  const [scoring, setScoring] = useState(false);
  const stop = useRef(false);

  const loadInfo = useCallback(() => {
    if (!root) return;
    gitInfo(root).then(
      (i) => {
        setInfo(i);
        setErr(null);
        setBranch(useStore.getState().gitBranch ?? i.refs.current ?? i.refs.head);
      },
      (e) => setErr(String(e)),
    );
  }, [root, setBranch]);

  useEffect(() => {
    stop.current = true;
    setInfo(null);
    setData(null);
    setBase(null);
    setPick(null);
    setExtra(new Map());
    setBranch(null);
    if (canTravel(root)) loadInfo();
    else setErr("Open a folder in the desktop app to see its Git history.");
  }, [root, loadInfo, setBranch]);

  useEffect(() => {
    if (!root || !branchName) return;
    setData(null);
    gitBranch(root, branchName).then(setData, (e) => setErr(String(e)));
  }, [root, branchName]);

  const scores = useMemo(() => {
    const m = new Map<string, Score>(extra);
    for (const s of data?.scores ?? []) m.set(s.sha, s);
    return m;
  }, [data, extra]);
  const stable = useMemo(() => new Map((data?.stable ?? []).map((s) => [s.sha, s.reason])), [data]);
  const tagsOf = useMemo(() => {
    const m = new Map<string, string[]>();
    for (const t of info?.refs.tags ?? []) m.set(t.sha, [...(m.get(t.sha) ?? []), t.name]);
    return m;
  }, [info]);

  const open = async (c: Commit) => {
    if (!root || busy) return;
    setBusy(c.sha);
    setErr(null);
    try {
      const r = await withProgress(`Reading ${short(c.sha)}`, () =>
        gitCompare(root, base?.sha ?? null, c.sha),
      );
      const baseCommit = base ?? data?.commits.find((x) => x.sha === r.compare.base) ?? null;
      showCompare(c, baseCommit, r.before, r.after, r.compare.diff);
    } catch (e) {
      if (!wasCancelled(e)) setErr(String(e));
    } finally {
      setBusy(null);
    }
  };

  const scoreAll = async () => {
    if (scoring) {
      stop.current = true;
      return;
    }
    if (!root || !data) return;
    stop.current = false;
    setScoring(true);
    const todo = toScore(data.commits, scores);
    const { setGitBusy } = useStore.getState();
    const cancel = () => {
      stop.current = true;
    };
    try {
      let k = 0;
      for (const c of todo) {
        if (stop.current) break;
        setGitBusy({
          label: `Rating commit ${k + 1} of ${todo.length}`,
          pct: Math.round((k / todo.length) * 100),
          cancel,
        });
        const s = await scoreAt(root, c.sha);
        setExtra((m) => new Map(m).set(s.sha, s));
        k += 1;
      }
    } catch (e) {
      setErr(String(e));
    } finally {
      setGitBusy(null);
      setScoring(false);
    }
  };

  const items = useMemo(() => (compare ? changeList(compare.diff) : []), [compare]);
  const [at, setAt] = useState<number | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new compare starts the tour over
  useEffect(() => setAt(null), [compare]);
  const goToChange = useStore((s) => s.goToChange);
  const go = (i: number) => {
    const c = items[i];
    if (!c) return;
    setAt(i);
    goToChange(c.id, c.kind, c.status === "removed");
  };
  const fns = compare ? tally(compare.diff.functions) : null;
  const current = info?.refs.current ?? "the current checkout";

  return (
    <aside className="ak-gitpanel" aria-label="Git history">
      <GitProgress />
      {root && info && <Remote root={root} info={info} onSaved={loadInfo} />}
      <section>
        <h3>Branch</h3>
        <div className="flex items-center gap-2">
          <GitBranch size={14} strokeWidth={2.4} />
          <select
            className="ak-git-input ak-git-select"
            aria-label="Branch or tag"
            value={branchName ?? ""}
            onChange={(e) => setBranch(e.target.value)}
          >
            {info?.refs.branches.map((b) => (
              <option key={b.name} value={b.name}>
                {b.name}
              </option>
            ))}
            {info && info.refs.tags.length > 0 && (
              <optgroup label="Tags">
                {info.refs.tags.map((t) => (
                  <option key={`t:${t.name}`} value={t.name}>
                    {t.name}
                  </option>
                ))}
              </optgroup>
            )}
          </select>
          {data && data.commits.length > 0 && (
            <button
              type="button"
              className={`ak-btn ${scoring ? "on" : ""}`}
              title="Rate integrity at each commit, newest first, to find stable versions"
              onClick={() => void scoreAll()}
            >
              {scoring ? (
                <Pause size={12} strokeWidth={2.6} />
              ) : (
                <Activity size={12} strokeWidth={2.6} />
              )}
              {scoring ? " Stop" : " Score"}
            </button>
          )}
        </div>
        {err && <div className="ak-ask-err mt-2">{err}</div>}
        {picked && (
          <div className="ak-muted mt-2 text-[12px]">
            Picked onto branch <b className="ak-mono">{picked.branch}</b>. Merge it when you are
            ready.
          </div>
        )}
      </section>
      <div className="ak-git-list">
        {!data && !err && <p className="ak-muted p-2">Reading Git history…</p>}
        {data?.commits.length === 0 && <p className="ak-muted p-2">No commits here.</p>}
        {data?.commits.map((c) => {
          const isHead = compare?.head.sha === c.sha;
          const s = scores.get(c.sha);
          const reason = stable.get(c.sha);
          const tags = tagsOf.get(c.sha) ?? [];
          const url = commitUrl(info?.web ?? null, c.sha);
          return (
            <div key={c.sha}>
              <button
                type="button"
                className={`ak-git-row ${isHead ? "on" : ""} ${base?.sha === c.sha ? "base" : ""}`}
                aria-pressed={isHead}
                onClick={() => void open(c)}
              >
                <span className="ak-git-row-top">
                  <GitCommitHorizontal size={14} strokeWidth={2.4} />
                  <span className="subject">{c.subject}</span>
                  {reason && (
                    <span className="ak-git-stable" title={`Stable: ${reason}`}>
                      <ShieldCheck size={14} strokeWidth={2.4} />
                    </span>
                  )}
                  {s && (
                    <span className="ak-chip" title="Integrity at this commit">
                      {s.grade} {s.score}
                    </span>
                  )}
                </span>
                <small>
                  <span className="ak-mono">{short(c.sha)}</span> · {day(c.date)} · {c.author}
                  {busy === c.sha && " · reading…"}
                </small>
                {tags.length > 0 && (
                  <small className="flex items-center gap-1">
                    <Tag size={11} strokeWidth={2.4} /> {tags.join(", ")}
                  </small>
                )}
              </button>
              {isHead && (
                <div className="px-2 pb-2">
                  {reason && <div className="ak-muted mb-1 text-[12px]">Stable: {reason}.</div>}
                  <div className="ak-git-actions">
                    <button
                      type="button"
                      className="ak-btn"
                      onClick={() => setBase(base?.sha === c.sha ? null : c)}
                    >
                      {base?.sha === c.sha ? "Clear base" : "Compare from here"}
                    </button>
                    <button type="button" className="ak-btn" onClick={() => setPick(c)}>
                      Cherry-pick…
                    </button>
                    {url && (
                      <a className="ak-btn" href={url} target="_blank" rel="noreferrer">
                        Open on remote
                      </a>
                    )}
                  </div>
                  {pick?.sha === c.sha && root && (
                    <div className="mt-2">
                      <PickCard
                        root={root}
                        commit={c}
                        current={current}
                        onCancel={() => setPick(null)}
                        onDone={(p) => {
                          setPick(null);
                          setPicked(p);
                          loadInfo();
                        }}
                      />
                    </div>
                  )}
                </div>
              )}
            </div>
          );
        })}
      </div>
      <section>
        <h3>Legend</h3>
        <Legend />
      </section>
      {compare && (
        <section>
          <h3>
            Changes <span className="ak-muted">{items.length}</span>
          </h3>
          <div className="ak-gitchanges-nav">
            <button
              type="button"
              className="ak-btn"
              aria-label="Previous change"
              disabled={items.length === 0}
              onClick={() => go(step(at, -1, items.length))}
            >
              <ChevronLeft size={14} strokeWidth={2.6} />
            </button>
            <span className="count">
              {at === null ? "Step through them" : `${at + 1} of ${items.length}`}
              {fns ? ` · functions +${fns.added} ~${fns.changed} -${fns.removed}` : ""}
            </span>
            <button
              type="button"
              className="ak-btn"
              aria-label="Next change"
              disabled={items.length === 0}
              onClick={() => go(step(at, 1, items.length))}
            >
              <ChevronRight size={14} strokeWidth={2.6} />
            </button>
          </div>
          <div className="ak-git-files">
            {items.length === 0 && <span className="ak-muted">No code changed.</span>}
            {items.map((c, i) => (
              <button
                key={`${c.kind}:${c.id}`}
                type="button"
                className={`ak-git-file ${c.status} ${at === i ? "on" : ""}`}
                title={`${c.path}: go to it on the Code map`}
                onClick={() => go(i)}
              >
                <span>{SIGN[c.status]}</span>
                <span className="truncate">{c.name}</span>
                {c.kind === "fn" && <span className="ak-git-path">{c.path.split("/").pop()}</span>}
              </button>
            ))}
          </div>
        </section>
      )}
    </aside>
  );
}

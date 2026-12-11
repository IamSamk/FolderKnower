// Git mode panel: the remote address, the branch's commits (tags and stable versions
// marked), what a picked commit changed, and cherry-pick. Reads Git only; the one write
// is a cherry-pick, which waits for the confirm button and lands on a new branch.

import {
  Activity,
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
  commitUrl,
  type GitInfo,
  gitBranch,
  gitCompare,
  gitInfo,
  gitPickApply,
  gitPickPreview,
  gitSetRemote,
  type Picked,
  tally,
  validRemote,
} from "../../lib/gitmode";
import { type Commit, diffSummary, type Score, scoreAt, toScore } from "../../lib/history";
import { useStore } from "../../store";
import "./git.css";
import { Legend } from "./GitBar";

const short = (sha: string) => sha.slice(0, 7);
const day = (iso: string) => iso.slice(0, 10);
const SIGN = { added: "+", removed: "-", changed: "~" } as const;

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
    gitPickPreview(root, commit.sha).then(
      (c) => setSummary(diffSummary(c.diff)),
      (e) => setErr(String(e)),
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
  const reveal = useStore((s) => s.reveal);
  const setView = useStore((s) => s.setView);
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
      const r = await gitCompare(root, base?.sha ?? null, c.sha);
      const baseCommit = base ?? data?.commits.find((x) => x.sha === r.compare.base) ?? null;
      showCompare(c, baseCommit, r.before, r.after, r.compare.diff);
    } catch (e) {
      setErr(String(e));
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
    try {
      for (const c of toScore(data.commits, scores)) {
        if (stop.current) break;
        const s = await scoreAt(root, c.sha);
        setExtra((m) => new Map(m).set(s.sha, s));
      }
    } catch (e) {
      setErr(String(e));
    } finally {
      setScoring(false);
    }
  };

  const files = compare?.diff.files ?? [];
  const fns = compare ? tally(compare.diff.functions) : null;
  const current = info?.refs.current ?? "the current checkout";

  return (
    <aside className="ak-gitpanel" aria-label="Git history">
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
            Changed files{" "}
            <span className="ak-muted">
              {files.length}
              {fns ? ` · functions +${fns.added} ~${fns.changed} -${fns.removed}` : ""}
            </span>
          </h3>
          <div className="ak-git-files">
            {files.length === 0 && <span className="ak-muted">No code files changed.</span>}
            {files.map((f) => (
              <button
                key={f.id}
                type="button"
                className={`ak-git-file ${f.status}`}
                disabled={f.status === "removed"}
                onClick={() => {
                  setView("architecture");
                  reveal(f.id);
                }}
              >
                <span>{SIGN[f.status]}</span>
                <span className="truncate">{f.name}</span>
              </button>
            ))}
          </div>
        </section>
      )}
    </aside>
  );
}

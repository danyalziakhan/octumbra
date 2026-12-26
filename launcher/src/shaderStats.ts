// "PROGRESS" counts all containers. "prepared" counts successful containers
// in its numerator and lists skipped containers separately.
export class ShaderStats {
  done: number | null = null
  total: number | null = null
  cached: number | null = null
  newlyTranslated: number | null = null
  pipelines: number | null = null
  skipped: number | null = null
  compatibility = false
  compileLimit: { reason: 'commit' | 'ram', workers: number } | null = null

  ingest(text: string): boolean {
    // This is the cap for new work, independent of progress and the size of the worker pool.
    if (text === 'COMPILE_LIMIT none 0') {
      this.compileLimit = null
      return true
    }
    const limit = text.match(/^COMPILE_LIMIT (commit|ram) ([12])$/)
    if (limit) {
      this.compileLimit = { reason: limit[1] === 'commit' ? 'commit' : 'ram', workers: Number(limit[2]) }
      return true
    }

    const prepared = text.match(/^\s*prepared\s+(\d+)\/(\d+) shaders \((\d+) cached, (\d+) newly translated, (\d+) pipelines, (\d+) skipped\)/i)
    if (prepared) {
      const [ok, total, cached, translated, pipelines, skipped] = prepared.slice(1).map(Number)
      this.compileLimit = null
      this.compatibility = false
      this.done = ok + skipped
      this.total = total
      this.cached = cached
      this.newlyTranslated = translated
      this.pipelines = pipelines
      this.skipped = skipped
      return true
    }

    const progress = text.match(/^\s*PROGRESS\s+(\d+)\/(\d+)/i)
    const counts = progress ?? text.match(/^\s*programs\s+(\d+)\s+translated\s+of\s+(\d+)/i)
    if (counts) {
      this.done = Number(counts[1])
      this.total = Number(counts[2])
      this.compatibility = !progress
      return true
    }

    // Legacy translate reports pipelines per stage. Duplicate input containers
    // say nothing about disk cache hits.
    const hits = text.match(/\b(?:cached|cache\s*hits?)[=:\s]+(\d+)/i)
    const pipes = text.match(/\bpipelines[=:\s]+(\d+)/i)
    const stage = text.match(/\bvalidated,\s+(\d+) pipelines\b/i)
    if (hits) this.cached = Number(hits[1])
    if (pipes) this.pipelines = Number(pipes[1])
    else if (stage) this.pipelines = (this.pipelines ?? 0) + Number(stage[1])
    return !!(hits || pipes || stage)
  }

  get label(): string {
    return this.compatibility ? 'Translated' : 'Processed'
  }

  summary(interrupted: boolean): string {
    const incomplete = interrupted || (!this.compatibility && this.done != null && this.total != null && this.done < this.total)
    const parts = [incomplete ? 'Shader preparation incomplete' : 'Shader preparation finished']
    if (this.done != null && this.total != null) {
      parts.push(this.label + ' ' + this.done.toLocaleString('en') + ' / ' + this.total.toLocaleString('en'))
    }
    if (this.cached != null) parts.push('Cached' + ' ' + this.cached.toLocaleString('en'))
    if (this.newlyTranslated != null) parts.push('Newly translated' + ' ' + this.newlyTranslated.toLocaleString('en'))
    if (this.pipelines != null) parts.push('Pipelines' + ' ' + this.pipelines.toLocaleString('en'))
    if (this.skipped != null) parts.push('Skipped' + ' ' + this.skipped.toLocaleString('en'))
    return parts.join(' · ')
  }
}

/** The scan names its folder before it has any counters. */
export function progressText(message: string): string {
  return /^containers\s+scanning for shaders$/i.test(message) ? 'Scanning game shader archives (1 to 2 min on first pass)…' : message
}

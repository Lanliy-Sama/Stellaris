<script>
  /** 逐字歌词渲染：words[{t,d,c}] 逐字高亮，无 words 时退化为整行文本。
   * @param line 歌词行 {t, l, words?}
   * @param position 当前播放位置（毫秒）
   * @param mode 'progressive' 逐字累积高亮 | 'active' 当前字高亮
   */
  let { line, position = 0, mode = 'progressive', class: className = '' } = $props();

  const words = $derived(Array.isArray(line?.words) && line.words.length ? line.words : null);

  function isDone(word) {
    const end = (word.t || 0) + (word.d || 0);
    if (mode === 'active') return position >= word.t && position < end;
    return position >= end;
  }
  function isCurrent(word) {
    const end = (word.t || 0) + (word.d || 0);
    return position >= word.t && position < end;
  }
</script>

{#if words}
  <span class="karaoke {className}" aria-label={line.l}>
    {#each words as word, i (i)}
      <span
        class="word"
        class:done={mode === 'progressive' ? position >= (word.t || 0) + (word.d || 0) : false}
        class:current={isCurrent(word)}
        class:passed={mode === 'active' && position >= (word.t || 0) + (word.d || 0)}
      >{word.c}</span>
    {/each}
  </span>
{:else}
  <span class={className}>{line?.l || ''}</span>
{/if}

<style>
  .karaoke { display: inline; }
  .word { transition: color 90ms linear, opacity 90ms linear; }
  /* 渐进模式：已唱过的字高亮，未唱到的半透明 */
  .word:not(.done):not(.current) { opacity: .92; }
  .word.current { color: var(--md-primary, #fff); }
  .word.done { opacity: 1; }
  /* active 模式：只有当前字高亮，唱过的变淡 */
  .karaoke:has(.current) .word.passed { opacity: .7; }
</style>

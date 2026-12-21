import { setLang, useLang, useT } from '../i18n';
import { useThumb } from './useThumb';

/** EN / 中文 at the foot of the sidebar. */
export function LangToggle() {
  const t = useT();
  const lang = useLang();
  const group = useThumb<HTMLDivElement>(lang);
  return (
    <div ref={group} className="seg tiny" role="group" aria-label={t.common.interfaceLanguage}>
      <span className="thumb" />
      <button type="button" data-on={lang === 'en'} aria-pressed={lang === 'en'} onClick={() => setLang('en')} lang="en">
        EN
      </button>
      <button type="button" data-on={lang === 'zh'} aria-pressed={lang === 'zh'} onClick={() => setLang('zh')} lang="zh-CN">
        中文
      </button>
    </div>
  );
}

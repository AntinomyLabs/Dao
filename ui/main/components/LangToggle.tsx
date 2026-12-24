import { uiLangs } from '../../shared/lang';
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
      {uiLangs.map(([id, { name, short, locale }]) => (
        <button key={id} type="button" data-on={lang === id} aria-pressed={lang === id} onClick={() => setLang(id)} lang={locale} title={name}>
          {short}
        </button>
      ))}
    </div>
  );
}

import { useEffect, useState } from 'react';
import { listInputDevices } from '../../../shared/api';
import { Row } from '../../components/Row';
import { Select } from '../../components/Select';
import { useT } from '../../i18n';
import { notifyError } from '../../state/notices';
import { setSetting, useSetting } from '../../state/settings';

const SYSTEM_DEFAULT = '';

export function MicrophoneRow() {
  const t = useT();
  const device = useSetting('inputDevice');
  const [devices, setDevices] = useState<string[]>([]);

  useEffect(() => {
    const read = () => void listInputDevices().then(setDevices, notifyError);
    read();
    // plugged in, or taken out of its case, while the window was in the background
    addEventListener('focus', read);
    return () => removeEventListener('focus', read);
  }, []);

  const options = [
    { value: SYSTEM_DEFAULT, label: t.general.systemDefault },
    ...devices.map((name) => ({ value: name, label: name })),
  ];
  // the chosen microphone is unplugged: keep it listed, so the choice is not silently lost
  if (device && !devices.includes(device)) options.push({ value: device, label: t.general.notConnected(device) });

  return (
    <Row id="microphone" title={t.general.microphone}>
      <Select
        aria-labelledby="microphone"
        value={device ?? SYSTEM_DEFAULT}
        options={options}
        onChange={(v) => setSetting('inputDevice', v === SYSTEM_DEFAULT ? null : v)}
      />
    </Row>
  );
}

import {tr} from '../app/l10n';
import {Notice} from '../ui';
import type {IconName} from '../ui';

/** A page the test shell does not have yet, named as the Flutter app names it. */
export function LaterPage(props: {title: string; icon: IconName}) {
  return (
    <Notice
      icon={props.icon}
      title={props.title}
      detail={tr('Coming in a later step of this test build.')}
    />
  );
}

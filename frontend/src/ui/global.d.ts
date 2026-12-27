import type * as ReactModule from 'react';

import type * as GrowthOSModule from '../../vendor/growthos/index';

declare global {
  interface Window {
    React: typeof ReactModule;
    GrowthOS: typeof GrowthOSModule;
  }
}

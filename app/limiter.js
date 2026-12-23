// PrimaPorts — garde-fou : autorise une action au plus `max` fois par période de `span` millisecondes.
'use strict';

module.exports = (max, span, now = Date.now) => {
  let times = [];
  return () => {
    times = times.filter(t => now() - t < span);
    if (times.length >= max) return false;
    times.push(now());
    return true;
  };
};

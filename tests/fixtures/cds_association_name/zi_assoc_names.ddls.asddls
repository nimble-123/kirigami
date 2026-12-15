define view entity ZI_ASSOC_NAMES
  as select from zsource
  association [0..1] to ZI_TARGET as _Good on _Good.id = zsource.id
  association [0..1] to ZI_OTHER  as Bad   on Bad.id   = zsource.id
{
  key id,
      _Good,
      Bad
}

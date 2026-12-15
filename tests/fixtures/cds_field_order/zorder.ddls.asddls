define view entity zorder as select from source
  association [1..1] to target as _Assoc on _Assoc.id = source.id
  association [0..*] to other on other.id = source.id
{
  field1,
  key id,
  @UI.hidden: true
  _Assoc[1:x = 'a'].name as n,
  other,
  field2
}
union select from c { c, key d }

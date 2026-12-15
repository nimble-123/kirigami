-- this is a comment
// this is fine
define view entity zcomment as select from t100 {
  key msgnr, -- trailing
  text /* block */
}
